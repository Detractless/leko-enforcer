//! Hand-written binding to the sherpa-onnx C API, loaded with `dlopen` at run time.
//! No C header exists on this Mac, so the config layout was read from the installed library
//! (v2.0.3, `GetOfflineRecognizerConfig`). Fields we never set live in zeroed reserved bytes,
//! which sherpa reads as its defaults. `ffi_config_layout_matches_debug_print` checks the layout.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};

/// `SherpaOnnxOfflineRecognizerConfig`, padded to a zeroed 4 KiB block.
#[repr(C)]
pub struct OfflineRecognizerConfig {
    pub sample_rate: i32,
    pub feature_dim: i32,
    pub encoder: *const c_char,
    pub decoder: *const c_char,
    pub joiner: *const c_char,
    _other_models: [u8; 0x68 - 0x20],
    pub tokens: *const c_char,
    pub num_threads: i32,
    pub debug: i32,
    pub provider: *const c_char,
    _model_rest: [u8; 0x200 - 0x80],
    _lm_config: [u8; 0x10],
    pub decoding_method: *const c_char,
    pub max_active_paths: i32,
    _tail: [u8; 4096 - 0x21c],
}

const _: () = {
    use std::mem::{offset_of, size_of};
    assert!(offset_of!(OfflineRecognizerConfig, encoder) == 0x08);
    assert!(offset_of!(OfflineRecognizerConfig, joiner) == 0x18);
    assert!(offset_of!(OfflineRecognizerConfig, tokens) == 0x68);
    assert!(offset_of!(OfflineRecognizerConfig, num_threads) == 0x70);
    assert!(offset_of!(OfflineRecognizerConfig, debug) == 0x74);
    assert!(offset_of!(OfflineRecognizerConfig, provider) == 0x78);
    assert!(offset_of!(OfflineRecognizerConfig, decoding_method) == 0x210);
    assert!(offset_of!(OfflineRecognizerConfig, max_active_paths) == 0x218);
    assert!(size_of::<OfflineRecognizerConfig>() == 4096);
};

type CreateRecognizerFn = unsafe extern "C" fn(*const OfflineRecognizerConfig) -> *const c_void;
type DestroyFn = unsafe extern "C" fn(*const c_void);
type CreateStreamFn = unsafe extern "C" fn(*const c_void) -> *const c_void;
type AcceptWaveformFn = unsafe extern "C" fn(*const c_void, c_int, *const f32, c_int);
type DecodeFn = unsafe extern "C" fn(*const c_void, *const c_void);
type ResultJsonFn = unsafe extern "C" fn(*const c_void) -> *const c_char;
type FreeJsonFn = unsafe extern "C" fn(*const c_char);
type VersionFn = unsafe extern "C" fn() -> *const c_char;

extern "C" {
    fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
}

const RTLD_NOW: c_int = 2;

/// The sherpa-onnx C library: `LEKO_SHERPA_C_API`, else `~/lib/libsherpa-onnx-c-api.dylib`.
pub fn library_path() -> PathBuf {
    if let Some(p) = std::env::var_os("LEKO_SHERPA_C_API") {
        return PathBuf::from(p);
    }
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".to_string())).join("lib/libsherpa-onnx-c-api.dylib")
}

fn last_dl_error() -> String {
    // SAFETY: dlerror returns null or a NUL-terminated string owned by the loader.
    let msg = unsafe { dlerror() };
    if msg.is_null() {
        "unknown dlopen error".to_string()
    } else {
        unsafe { CStr::from_ptr(msg) }.to_string_lossy().into_owned()
    }
}

/// Function table loaded from the C library. The library stays loaded for the process.
pub struct SherpaApi {
    create_recognizer: CreateRecognizerFn,
    destroy_recognizer: DestroyFn,
    create_stream: CreateStreamFn,
    destroy_stream: DestroyFn,
    accept_waveform: AcceptWaveformFn,
    decode: DecodeFn,
    result_json: ResultJsonFn,
    free_json: FreeJsonFn,
    version: VersionFn,
}

impl SherpaApi {
    pub fn load(path: &Path) -> Result<Self, String> {
        let c_path = CString::new(path.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
        // SAFETY: c_path is NUL-terminated; the handle is never closed, so symbols stay valid.
        let handle = unsafe { dlopen(c_path.as_ptr(), RTLD_NOW) };
        if handle.is_null() {
            return Err(format!("dlopen {}: {}", path.display(), last_dl_error()));
        }
        let sym = |name: &str| -> Result<*mut c_void, String> {
            let c_name = CString::new(name).map_err(|e| e.to_string())?;
            // SAFETY: handle is a live dlopen handle and c_name is NUL-terminated.
            let p = unsafe { dlsym(handle, c_name.as_ptr()) };
            if p.is_null() { Err(format!("missing symbol {name}")) } else { Ok(p) }
        };
        // SAFETY: each symbol is cast to the signature exported by sherpa-onnx 2.0.3.
        unsafe {
            Ok(Self {
                create_recognizer: std::mem::transmute::<*mut c_void, CreateRecognizerFn>(sym("SherpaOnnxCreateOfflineRecognizer")?),
                destroy_recognizer: std::mem::transmute::<*mut c_void, DestroyFn>(sym("SherpaOnnxDestroyOfflineRecognizer")?),
                create_stream: std::mem::transmute::<*mut c_void, CreateStreamFn>(sym("SherpaOnnxCreateOfflineStream")?),
                destroy_stream: std::mem::transmute::<*mut c_void, DestroyFn>(sym("SherpaOnnxDestroyOfflineStream")?),
                accept_waveform: std::mem::transmute::<*mut c_void, AcceptWaveformFn>(sym("SherpaOnnxAcceptWaveformOffline")?),
                decode: std::mem::transmute::<*mut c_void, DecodeFn>(sym("SherpaOnnxDecodeOfflineStream")?),
                result_json: std::mem::transmute::<*mut c_void, ResultJsonFn>(sym("SherpaOnnxGetOfflineStreamResultAsJson")?),
                free_json: std::mem::transmute::<*mut c_void, FreeJsonFn>(sym("SherpaOnnxDestroyOfflineStreamResultJson")?),
                version: std::mem::transmute::<*mut c_void, VersionFn>(sym("SherpaOnnxGetVersionStr")?),
            })
        }
    }

    /// Library version string, such as `2.0.3`.
    pub fn version(&self) -> String {
        // SAFETY: returns a static NUL-terminated string.
        let p = unsafe { (self.version)() };
        if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
    }
}

/// Settings for a Kroko transducer recognizer.
pub struct RecognizerSettings {
    pub model_dir: PathBuf,
    pub num_threads: i32,
    pub decoding_method: String,
    pub max_active_paths: i32,
    pub debug: bool,
}

fn c_string(p: &Path) -> Result<CString, String> {
    CString::new(p.to_string_lossy().as_bytes()).map_err(|e| e.to_string())
}

/// A loaded recognizer. Each decode uses a fresh stream.
pub struct Recognizer<'a> {
    api: &'a SherpaApi,
    ptr: *const c_void,
}

impl<'a> Recognizer<'a> {
    /// Build the config and create the recognizer. Sherpa copies every string, so the
    /// `CString`s only need to live for this call. Null means sherpa rejected the config.
    pub fn create(api: &'a SherpaApi, s: &RecognizerSettings) -> Result<Self, String> {
        let encoder = c_string(&s.model_dir.join("encoder.onnx"))?;
        let decoder = c_string(&s.model_dir.join("decoder.onnx"))?;
        let joiner = c_string(&s.model_dir.join("joiner.onnx"))?;
        let tokens = c_string(&s.model_dir.join("tokens.txt"))?;
        let provider = CString::new("cpu").map_err(|e| e.to_string())?;
        let method = CString::new(s.decoding_method.as_str()).map_err(|e| e.to_string())?;
        // SAFETY: all-zero is valid for this struct (integers and null pointers).
        let mut cfg: Box<OfflineRecognizerConfig> = Box::new(unsafe { std::mem::zeroed() });
        cfg.sample_rate = 16_000;
        cfg.feature_dim = 80;
        cfg.encoder = encoder.as_ptr();
        cfg.decoder = decoder.as_ptr();
        cfg.joiner = joiner.as_ptr();
        cfg.tokens = tokens.as_ptr();
        cfg.num_threads = s.num_threads;
        cfg.debug = i32::from(s.debug);
        cfg.provider = provider.as_ptr();
        cfg.decoding_method = method.as_ptr();
        cfg.max_active_paths = s.max_active_paths;
        // SAFETY: cfg points to a 4 KiB block laid out as checked above; the strings outlive the call.
        let ptr = unsafe { (api.create_recognizer)(&*cfg) };
        if ptr.is_null() {
            return Err(format!("sherpa rejected the recognizer config for {}", s.model_dir.display()));
        }
        Ok(Self { api, ptr })
    }

    /// Decode 16 kHz mono samples and return the trimmed `text` field of sherpa's result JSON.
    pub fn decode(&self, samples: &[f32]) -> Result<String, String> {
        let n = c_int::try_from(samples.len()).map_err(|_| "too many samples".to_string())?;
        // SAFETY: ptr is a live recognizer; the stream is destroyed before returning.
        unsafe {
            let stream = (self.api.create_stream)(self.ptr);
            if stream.is_null() {
                return Err("sherpa could not create a stream".to_string());
            }
            (self.api.accept_waveform)(stream, 16_000, samples.as_ptr(), n);
            (self.api.decode)(self.ptr, stream);
            let json = (self.api.result_json)(stream);
            let text = if json.is_null() {
                Err("sherpa returned no result".to_string())
            } else {
                let raw = CStr::from_ptr(json).to_string_lossy().into_owned();
                (self.api.free_json)(json);
                serde_json::from_str::<serde_json::Value>(&raw)
                    .map_err(|e| format!("bad result json: {e}"))
                    .map(|v| v.get("text").and_then(|t| t.as_str()).unwrap_or("").trim().to_string())
            };
            (self.api.destroy_stream)(stream);
            text
        }
    }
}

impl Drop for Recognizer<'_> {
    fn drop(&mut self) {
        // SAFETY: ptr came from create_recognizer and is destroyed once.
        unsafe { (self.api.destroy_recognizer)(self.ptr) }
    }
}
