use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::OnceLock;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::{NSArray, NSString, NSURL};
use objc2_metal::{
    MTLBinaryArchive, MTLBinaryArchiveDescriptor, MTLCommandBuffer, MTLCommandEncoder,
    MTLCommandQueue, MTLComputeCommandEncoder, MTLComputePipelineDescriptor,
    MTLComputePipelineState, MTLCreateSystemDefaultDevice, MTLDevice, MTLLibrary,
    MTLPipelineOption, MTLResourceOptions,
};

use crate::msi::metal::gemm::{variant_pipelines, VARIANT};
use crate::types::DecisionError;

/// Every kernel; the GEMM lives in its own file. The archive name hashes this whole source.
pub(in crate::msi) const SHADER_SOURCE: &str =
    concat!(include_str!("shaders.metal"), include_str!("attention.metal"), include_str!("gemm_simd.metal"));

/// Kernels built at start-up, in `MetalContext` field order, before the two GEMM variants.
const KERNELS: [&str; 5] = ["embed_and_norm", "layer_norm_no_bias", "rope_qkv", "attn_tiled", "pool_last2"];

type Pso = Retained<ProtocolObject<dyn MTLComputePipelineState>>;
type Archive = Retained<ProtocolObject<dyn MTLBinaryArchive>>;
/// Pipeline label (for errors) and its descriptor.
pub(super) type Pipeline = (String, Retained<MTLComputePipelineDescriptor>);

/// Where this start-up got its compiled shaders (contract AC-004).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchiveState {
    /// Every pipeline came from the archive for this shader source.
    Loaded,
    /// Compiled from source, and a fresh archive was written through a temp file and rename.
    Built,
    /// Compiled from source; the archive could not be written.
    Unavailable,
}

/// Holds Metal device, command queue, compiled compute pipelines, and `MTLBinaryArchive` cache.
pub struct MetalContext {
    pub device: Retained<ProtocolObject<dyn MTLDevice>>,
    pub queue: Retained<ProtocolObject<dyn MTLCommandQueue>>,
    pub pso_embed_norm: Pso,
    pub pso_layer_norm: Pso,
    pub pso_rope_qkv: Pso,
    pub pso_attn: Pso,
    pub pso_pool_last2: Pso,
    /// The `gemm::VARIANT` specialization of `gemm_nt_f32_f16_simd`.
    pub pso_gemm: Pso,
    /// The same variant with half activations in and GeGLU in its store, for the Wi GEMM.
    pub pso_gemm_geglu: Pso,
    /// The same variant reading its activations as half, after a layer norm or GeGLU.
    pub pso_gemm_half_source: Pso,
    pub archive_state: ArchiveState,
}

/// FNV-1a 64-bit: the archive key only has to change when the shader source changes.
fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Hash of the shader source that names the binary archive.
pub fn shader_hash() -> u64 {
    fnv1a64(SHADER_SOURCE.as_bytes())
}

/// Archive next to the weights, `<weights stem>.<16 hex of shader_hash>.metallib_archive`, so a
/// changed shader never loads a stale archive. The old unkeyed archive is simply never opened.
pub fn archive_path_for(weights_path: &Path) -> PathBuf {
    keyed_archive_path(weights_path, shader_hash())
}

fn keyed_archive_path(weights_path: &Path, hash: u64) -> PathBuf {
    weights_path.with_extension(format!("{hash:016x}.metallib_archive"))
}

fn file_url(path: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}

fn pipeline(lib: &ProtocolObject<dyn MTLLibrary>, fn_name: &str) -> Result<Pipeline, DecisionError> {
    let func = lib
        .newFunctionWithName(&NSString::from_str(fn_name))
        .ok_or_else(|| DecisionError::Runtime(format!("missing Metal function {fn_name}")))?;
    let desc = MTLComputePipelineDescriptor::new();
    desc.setComputeFunction(Some(&func));
    Ok((fn_name.to_string(), desc))
}

/// Build every pipeline. With an archive, a pipeline missing from it is an error instead of a
/// silent compile, so a stale archive is noticed.
fn make_psos(
    device: &ProtocolObject<dyn MTLDevice>,
    pipelines: &[Pipeline],
    archive: Option<&ProtocolObject<dyn MTLBinaryArchive>>,
) -> Result<Vec<Pso>, DecisionError> {
    let option = if archive.is_some() { MTLPipelineOption::FailOnBinaryArchiveMiss } else { MTLPipelineOption::None };
    let archives = archive.map(|a| NSArray::from_slice(&[a]));
    pipelines
        .iter()
        .map(|(name, desc)| {
            desc.setBinaryArchives(archives.as_deref());
            let pso = device.newComputePipelineStateWithDescriptor_options_reflection_error(desc, option, None);
            desc.setBinaryArchives(None);
            pso.map_err(|e| DecisionError::Runtime(format!("pipeline {name} failed: {e}")))
        })
        .collect()
}

fn load_archive(device: &ProtocolObject<dyn MTLDevice>, path: &Path) -> Result<Archive, DecisionError> {
    let desc = MTLBinaryArchiveDescriptor::new();
    desc.setUrl(Some(&file_url(path)));
    device
        .newBinaryArchiveWithDescriptor_error(&desc)
        .map_err(|e| DecisionError::Runtime(format!("archive load failed: {e}")))
}

/// Serialize every pipeline into a fresh archive: a temp file first, then a rename, so a crash
/// leaves the old archive or none, never a half-written one.
fn write_archive(device: &ProtocolObject<dyn MTLDevice>, pipelines: &[Pipeline], path: &Path) -> Result<(), String> {
    let arch = device
        .newBinaryArchiveWithDescriptor_error(&MTLBinaryArchiveDescriptor::new())
        .map_err(|e| format!("create: {e}"))?;
    for (name, desc) in pipelines {
        arch.addComputePipelineFunctionsWithDescriptor_error(desc).map_err(|e| format!("{name}: {e}"))?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let res = arch
        .serializeToURL_error(&file_url(&tmp))
        .map_err(|e| format!("serialize: {e}"))
        .and_then(|()| std::fs::rename(&tmp, path).map_err(|e| format!("rename: {e}")));
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// Load every pipeline from the shader-keyed archive, or compile from source and write a fresh
/// archive. A missing, empty or corrupt archive costs one stderr line and never stops start-up.
type Built = Result<(Vec<Pso>, ArchiveState), DecisionError>;
fn build_pipelines(device: &ProtocolObject<dyn MTLDevice>, pipelines: &[Pipeline], path: &Path) -> Built {
    let reason = if path.is_file() {
        match load_archive(device, path).and_then(|a| make_psos(device, pipelines, Some(&a))) {
            Ok(psos) => return Ok((psos, ArchiveState::Loaded)),
            Err(e) => e.to_string(),
        }
    } else {
        "missing".to_string()
    };
    let psos = make_psos(device, pipelines, None)?;
    let (state, outcome) = match write_archive(device, pipelines, path) {
        Ok(()) => (ArchiveState::Built, "wrote a new one".to_string()),
        Err(e) => (ArchiveState::Unavailable, format!("could not write a new one: {e}")),
    };
    eprintln!("glide: shader archive {} not used ({reason}); compiled from source and {outcome}", path.display());
    Ok((psos, state))
}

impl MetalContext {
    /// Initialize Metal device, queue, and pipelines, caching compiled binaries in the
    /// shader-keyed archive at `archive_path` (see `archive_path_for`).
    pub fn new(archive_path: &Path) -> Result<Self, DecisionError> {
        let device = MTLCreateSystemDefaultDevice()
            .ok_or_else(|| DecisionError::Runtime("no Metal GPU device available".to_string()))?;
        let queue = device
            .newCommandQueue()
            .ok_or_else(|| DecisionError::Runtime("failed to create MTLCommandQueue".to_string()))?;
        let lib = device
            .newLibraryWithSource_options_error(&NSString::from_str(SHADER_SOURCE), None)
            .map_err(|e| DecisionError::Runtime(format!("Metal shader compile failed: {e}")))?;
        let mut pipelines = KERNELS.iter().map(|n| pipeline(&lib, n)).collect::<Result<Vec<_>, _>>()?;
        pipelines.extend(variant_pipelines(&lib, &[VARIANT, VARIANT.with_geglu().with_half_source(), VARIANT.with_half_source()])?);
        let (psos, archive_state) = build_pipelines(&device, &pipelines, archive_path)?;
        let [pso_embed_norm, pso_layer_norm, pso_rope_qkv, pso_attn, pso_pool_last2, pso_gemm, pso_gemm_geglu, half] =
            <[Pso; 8]>::try_from(psos).map_err(|_| DecisionError::Runtime("pipeline count mismatch".to_string()))?;
        Ok(Self {
            device, queue, pso_embed_norm, pso_layer_norm, pso_rope_qkv, pso_attn, pso_pool_last2, pso_gemm, pso_gemm_geglu,
            pso_gemm_half_source: half, archive_state,
        })
    }

    /// Wrap a 16 KiB-aligned `mmap` payload pointer in a zero-copy `MTLBuffer`.
    pub unsafe fn wrap_no_copy(
        &self,
        ptr: *const u8,
        len: usize,
    ) -> Result<Retained<ProtocolObject<dyn objc2_metal::MTLBuffer>>, DecisionError> {
        let nn = NonNull::new(ptr as *mut c_void)
            .ok_or_else(|| DecisionError::Runtime("null mmap pointer".to_string()))?;
        self.device
            .newBufferWithBytesNoCopy_length_options_deallocator(
                nn,
                len,
                MTLResourceOptions::StorageModeShared,
                None,
            )
            .ok_or_else(|| {
                DecisionError::Runtime("newBufferWithBytesNoCopy failed (check 16 KiB alignment)".to_string())
            })
    }
}

/// Env flag for opt-in per-stage GPU timing (profiling only; production never sets it).
pub const GPU_STAGES_ENV: &str = "LEKO_GLIDE_GPU_STAGES";

type CmdBuf = Retained<ProtocolObject<dyn MTLCommandBuffer>>;
type Encoder = Retained<ProtocolObject<dyn MTLComputeCommandEncoder>>;

/// True when `LEKO_GLIDE_GPU_STAGES=1`; read once per process.
pub fn gpu_stages_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var(GPU_STAGES_ENV).is_ok_and(|v| v == "1"))
}

fn open_encoder(queue: &ProtocolObject<dyn MTLCommandQueue>) -> Result<(CmdBuf, Encoder), DecisionError> {
    let cmd = queue
        .commandBuffer()
        .ok_or_else(|| DecisionError::Runtime("commandBuffer failed".to_string()))?;
    let enc = cmd
        .computeCommandEncoder()
        .ok_or_else(|| DecisionError::Runtime("computeCommandEncoder failed".to_string()))?;
    Ok((cmd, enc))
}

/// Records one Metal forward pass.
/// Default: one command buffer and one compute encoder for the whole pass, exactly as before.
/// With `LEKO_GLIDE_GPU_STAGES=1`: every `stage` call gets its own command buffer, GPU time
/// (`GPUEndTime - GPUStartTime`) is summed per stage name, and one JSON line per forward is
/// printed to stderr, prefixed `glide-gpu-stages `.
pub struct StageEncoder<'q> {
    queue: &'q ProtocolObject<dyn MTLCommandQueue>,
    timed: bool,
    cmd: CmdBuf,
    enc: Encoder,
    current: Option<&'static str>,
    done: Vec<(&'static str, CmdBuf)>,
}

impl<'q> StageEncoder<'q> {
    pub fn begin(queue: &'q ProtocolObject<dyn MTLCommandQueue>) -> Result<Self, DecisionError> {
        let (cmd, enc) = open_encoder(queue)?;
        let timed = gpu_stages_enabled();
        Ok(Self { queue, timed, cmd, enc, current: None, done: Vec::new() })
    }

    /// Encoder for the next dispatch, labeled `name`. Untimed: always the same encoder.
    pub fn stage(
        &mut self,
        name: &'static str,
    ) -> Result<&ProtocolObject<dyn MTLComputeCommandEncoder>, DecisionError> {
        if self.timed {
            if let Some(prev) = self.current.replace(name) {
                self.enc.endEncoding();
                self.cmd.commit();
                let (cmd, enc) = open_encoder(self.queue)?;
                self.enc = enc;
                let old = std::mem::replace(&mut self.cmd, cmd);
                self.done.push((prev, old));
            }
        }
        Ok(&self.enc)
    }

    /// End encoding, commit, and wait for the GPU. Timed: print the per-stage report.
    pub fn finish(self, batch: usize, seq_len: usize) {
        let Self { timed, cmd, enc, current, mut done, .. } = self;
        enc.endEncoding();
        cmd.commit();
        cmd.waitUntilCompleted();
        if !timed {
            return;
        }
        if let Some(name) = current {
            done.push((name, cmd));
        }
        report_stages(&done, batch, seq_len);
    }
}

fn report_stages(done: &[(&'static str, CmdBuf)], batch: usize, seq_len: usize) {
    let mut stages = serde_json::Map::new();
    let mut total = 0.0_f64;
    for (name, cmd) in done {
        cmd.waitUntilCompleted();
        let ms = (cmd.GPUEndTime() - cmd.GPUStartTime()) * 1000.0;
        total += ms;
        let prev = stages.get(*name).and_then(|v| v.as_f64()).unwrap_or(0.0);
        stages.insert((*name).to_string(), serde_json::json!(prev + ms));
    }
    let line = serde_json::json!({
        "batch": batch,
        "seq_len": seq_len,
        "command_buffers": done.len(),
        "gpu_total_ms": total,
        "stages_ms": stages,
    });
    eprintln!("glide-gpu-stages {line}");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contract AC-004 with DATA-1 to DATA-3: the archive name follows the shader source, and a
    /// missing, empty, corrupt or truncated archive is rebuilt through a temp file and then loads.
    #[test]
    fn archive_is_keyed_by_shader_and_survives_corrupt_file() {
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
        let dir = tempfile::tempdir().expect("temp dir");
        let weights = dir.path().join("glide-test.glidem");
        let path = archive_path_for(&weights);
        let name = path.file_name().and_then(|n| n.to_str()).expect("archive name");
        assert_eq!(name, format!("glide-test.{:016x}.metallib_archive", shader_hash()));
        let changed = keyed_archive_path(&weights, fnv1a64(b"a changed shader"));
        assert_ne!(path, changed, "a changed shader must get a new archive name");
        let open = || match MetalContext::new(&path) {
            Ok(ctx) => Some(ctx.archive_state),
            Err(e) if e.to_string().contains("no Metal GPU device") => {
                eprintln!("archive: SKIP, Metal unavailable: {e}");
                None
            }
            Err(e) => panic!("Metal context failed: {e}"),
        };
        let Some(first) = open() else { return };
        assert_eq!(first, ArchiveState::Built, "a missing archive is compiled and written");
        assert_eq!(open(), Some(ArchiveState::Loaded), "the next start loads it");
        let good = std::fs::read(&path).expect("archive bytes");
        let bad: [(&str, &[u8]); 3] = [("empty", b""), ("corrupt", b"not a metal archive"), ("truncated", &good[..good.len() / 2])];
        for (what, bytes) in bad {
            std::fs::write(&path, bytes).expect("write bad archive");
            assert_eq!(open(), Some(ArchiveState::Built), "{what} archive: start-up continues and rebuilds it");
            assert_eq!(open(), Some(ArchiveState::Loaded), "{what} archive: the rebuilt one loads");
        }
        let left: Vec<_> = std::fs::read_dir(dir.path()).expect("dir").map(|e| e.expect("entry").file_name()).collect();
        assert_eq!(left.len(), 1, "only the archive is left, no temp files: {left:?}");
    }
}
