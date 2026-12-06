use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use leko_glide::scoring::Scorer;
use leko_glide::{ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult};
use serde_json::json;

const WARM_BUF_BYTES: usize = 1 << 20;

/// Stream a model file sequentially through a 1 MiB buffer on a background thread.
pub fn warm_model_file(path: PathBuf) -> std::thread::JoinHandle<u64> {
    std::thread::spawn(move || {
        let Ok(mut file) = File::open(&path) else {
            return 0;
        };
        let mut buf = vec![0u8; WARM_BUF_BYTES];
        let mut total = 0u64;
        while let Ok(n) = file.read(&mut buf) {
            if n == 0 {
                break;
            }
            total += n as u64;
        }
        total
    })
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Swappable STT backend (`sherpa-onnx` Kroko + Parakeet 2nd-pass retry on in-RAM audio).
pub trait SttBackend: Send + Sync {
    fn transcribe_primary(&self, audio_16k: &[f32]) -> Result<String, String>;
    fn transcribe_parakeet_retry(&self, audio_16k: &[f32]) -> Result<String, String>;
    fn transcribe_primary_cancellable(&self, audio_16k: &[f32], cancel: &AtomicBool) -> Result<String, String> {
        if cancel.load(Ordering::Relaxed) { return Err("stt cancelled".to_string()); }
        self.transcribe_primary(audio_16k)
    }
    fn transcribe_parakeet_retry_cancellable(&self, audio_16k: &[f32], cancel: &AtomicBool) -> Result<String, String> {
        if cancel.load(Ordering::Relaxed) { return Err("stt cancelled".to_string()); }
        self.transcribe_parakeet_retry(audio_16k)
    }
    fn is_loaded(&self) -> bool;
    fn unload(&self);
}

/// Swappable TTS backend (exits-when-idle native/external TTS or OS fallback).
pub trait TtsBackend: Send + Sync {
    fn speak(&self, text: &str) -> Result<(), String>;
    fn is_loaded(&self) -> bool;
    fn unload(&self);
}

/// Lightweight zero-Python OS speech fallback (`say` on macOS) or external TTS worker hook.
pub struct NativeOsTts {
    pub custom_cmd: Option<PathBuf>,
}

impl Default for NativeOsTts {
    fn default() -> Self {
        let custom_cmd = std::env::var_os("LEKO_TTS_WORKER_BIN").map(PathBuf::from);
        Self { custom_cmd }
    }
}

impl NativeOsTts {
    /// Synthesize via exits-when-idle `ptts` ("Zoey") or OS fallback, calling `on_ready(duration_ms)` before playback and streaming 40 ms RMS `audio_level` events.
    pub fn speak_with_ready_and_levels<R, F>(
        &self,
        text: &str,
        cancel: Option<&std::sync::atomic::AtomicBool>,
        mut on_ready: R,
        on_level: F,
    ) -> Result<u64, String>
    where
        R: FnMut(u64),
        F: FnMut(serde_json::Value),
    {
        if text.trim().is_empty() {
            return Ok(0);
        }
        if let Some(ref bin) = self.custom_cmd {
            on_ready(0);
            let status = Command::new(bin)
                .arg(text)
                .status()
                .map_err(|e| format!("tts worker failed: {e}"))?;
            if !status.success() {
                return Err("tts worker exited non-zero".to_string());
            }
            return Ok(0);
        }
        #[cfg(target_os = "macos")]
        {
            crate::audio::speak_macos_with_levels(text, now_ms(), cancel, on_ready, on_level)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (cancel, &mut on_ready, &on_level);
            Ok(0)
        }
    }
}

impl TtsBackend for NativeOsTts {
    fn speak(&self, text: &str) -> Result<(), String> {
        self.speak_with_ready_and_levels(text, None, |_| (), |_| ()).map(|_| ())
    }
    fn is_loaded(&self) -> bool { false }
    fn unload(&self) {}
}

/// Exits-when-idle `sherpa-onnx` STT worker wrapper (0.0 MB when idle, 1 MiB page-cache pre-warm).
pub struct SherpaOnnxSttWorker {
    pub kroko_model_dir: PathBuf,
    pub parakeet_model_dir: PathBuf,
    pub warm_count: AtomicU64,
}

impl Default for SherpaOnnxSttWorker {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let base = PathBuf::from(home).join("Library/Application Support/Leko/models");
        let kroko_model_dir = std::env::var_os("LEKO_KROKO_MODEL_DIR").map(PathBuf::from).unwrap_or_else(|| base.join("kroko-asr-xl-en-offline"));
        let parakeet_model_dir = std::env::var_os("LEKO_PARAKEET_MODEL_DIR").map(PathBuf::from).unwrap_or_else(|| base.join("parakeet-tdt-0.6b-v2-int8"));
        Self { kroko_model_dir, parakeet_model_dir, warm_count: AtomicU64::new(0) }
    }
}

impl SttBackend for SherpaOnnxSttWorker {
    fn transcribe_primary(&self, audio_16k: &[f32]) -> Result<String, String> {
        crate::dictation::oneshot::run_sherpa_offline(&self.kroko_model_dir, audio_16k, now_ms())
    }
    fn transcribe_parakeet_retry(&self, audio_16k: &[f32]) -> Result<String, String> {
        if std::env::var("LEKO_PARAKEET_AUTO_RETRY").as_deref() == Ok("0") { return Ok(String::new()); }
        crate::dictation::oneshot::run_sherpa_offline(&self.parakeet_model_dir, audio_16k, now_ms())
    }
    fn transcribe_primary_cancellable(&self, audio_16k: &[f32], cancel: &AtomicBool) -> Result<String, String> {
        crate::dictation::oneshot::run_sherpa_offline_cancellable(&self.kroko_model_dir, audio_16k, now_ms(), Some(cancel))
    }
    fn transcribe_parakeet_retry_cancellable(&self, audio_16k: &[f32], cancel: &AtomicBool) -> Result<String, String> {
        if std::env::var("LEKO_PARAKEET_AUTO_RETRY").as_deref() == Ok("0") { return Ok(String::new()); }
        crate::dictation::oneshot::run_sherpa_offline_cancellable(&self.parakeet_model_dir, audio_16k, now_ms(), Some(cancel))
    }
    fn is_loaded(&self) -> bool { false }
    fn unload(&self) {
        let enc = self.kroko_model_dir.join("encoder.onnx");
        if enc.is_file() {
            self.warm_count.fetch_add(1, Ordering::Relaxed);
            let _ = warm_model_file(enc);
        }
    }
}

struct ChildHandle {
    child: Child,
    stdin: Option<std::process::ChildStdin>,
    stdout: Option<BufReader<std::process::ChildStdout>>,
}

/// Exits-when-idle `glide-eval-cli` worker that pre-spawns on `ptt_start`.
pub struct GlideWorker {
    pub bin: PathBuf,
    pub ep: String,
    pub warm_file: Option<PathBuf>,
    pub idle_timeout: Duration,
    handle: Mutex<Option<ChildHandle>>,
    turn_cancel: Mutex<Option<Arc<AtomicBool>>>,
    last_used_ms: AtomicU64,
    exits: AtomicU64,
    warm_count: AtomicU64,
}

impl GlideWorker {
    pub fn new(bin: PathBuf, ep: String, warm_file: Option<PathBuf>, idle_timeout: Duration) -> Arc<Self> {
        let w = Arc::new(Self {
            bin,
            ep,
            warm_file,
            idle_timeout,
            handle: Mutex::new(None),
            turn_cancel: Mutex::new(None),
            last_used_ms: AtomicU64::new(now_ms()),
            exits: AtomicU64::new(0),
            warm_count: AtomicU64::new(0),
        });
        w.trigger_warm();
        w
    }

    /// Bind the active turn's cancel token so an in-flight Glide call aborts on stop.
    pub fn set_turn_cancel(&self, cancel: Option<Arc<AtomicBool>>) {
        *self.turn_cancel.lock().unwrap_or_else(|p| p.into_inner()) = cancel;
    }

    pub fn trigger_warm(&self) {
        if let Some(ref p) = self.warm_file {
            if p.is_file() {
                self.warm_count.fetch_add(1, Ordering::Relaxed);
                let _ = warm_model_file(p.clone());
            }
        }
    }

    /// Pre-spawn `glide-eval-cli` in the background on `ptt_start`.
    pub fn prespawn_on_ptt_start(self: &Arc<Self>) {
        let w = Arc::clone(self);
        std::thread::spawn(move || {
            let _ = w.ensure_started();
        });
    }

    pub fn ensure_started(&self) -> Result<(), DecisionError> {
        let mut guard = self.handle.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_some() {
            return Ok(());
        }
        let mut child = Command::new(&self.bin)
            .args(["--ep", &self.ep, "--no-sha"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| DecisionError::Runtime(format!("spawn glide worker: {e}")))?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().map(BufReader::new);
        *guard = Some(ChildHandle { child, stdin, stdout });
        self.last_used_ms.store(now_ms(), Ordering::Release);
        Ok(())
    }

    pub fn is_running(&self) -> bool { self.handle.lock().unwrap_or_else(|p| p.into_inner()).is_some() }
    pub fn exit_count(&self) -> u64 { self.exits.load(Ordering::Relaxed) }
    pub fn warm_count(&self) -> u64 { self.warm_count.load(Ordering::Relaxed) }

    pub fn stop(&self) {
        let mut guard = self.handle.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(mut h) = guard.take() {
            drop(h.stdin.take());
            let _ = h.child.kill();
            let _ = h.child.wait();
            self.exits.fetch_add(1, Ordering::Relaxed);
            self.trigger_warm();
        }
    }

    /// Unload the child worker if it has been idle longer than `self.idle_timeout`.
    pub fn maybe_unload_if_idle(&self) {
        if !self.is_running() || self.idle_timeout.is_zero() {
            return;
        }
        let last = self.last_used_ms.load(Ordering::Acquire);
        if last > 0 && now_ms().saturating_sub(last) >= self.idle_timeout.as_millis() as u64 {
            self.stop();
        }
    }
}

impl GlideWorker {
    fn send_and_recv(&self, line: &str) -> Result<String, DecisionError> {
        let cancel = self.turn_cancel.lock().unwrap_or_else(|p| p.into_inner()).clone();
        if cancel.as_ref().is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Err(DecisionError::Runtime("glide cancelled".into()));
        }
        self.ensure_started()?;
        let mut guard = self.handle.lock().unwrap_or_else(|p| p.into_inner());
        let h = guard.as_mut().ok_or_else(|| DecisionError::Runtime("missing glide".into()))?;
        if let Some(ref mut stdin) = h.stdin {
            if let Err(e) = writeln!(stdin, "{line}").and_then(|_| stdin.flush()) {
                let _ = h.child.kill(); let _ = h.child.wait(); *guard = None;
                return Err(DecisionError::Runtime(format!("glide write: {e}")));
            }
        }
        let Some(mut stdout) = h.stdout.take() else {
            return Err(DecisionError::Runtime("missing glide stdout".into()));
        };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut resp = String::new();
            let res = stdout.read_line(&mut resp).map(|_| resp);
            let _ = tx.send((stdout, res));
        });
        let deadline = std::time::Instant::now() + Duration::from_secs(12);
        loop {
            if cancel.as_ref().is_some_and(|c| c.load(Ordering::Relaxed)) {
                let _ = h.child.kill(); let _ = h.child.wait(); *guard = None;
                return Err(DecisionError::Runtime("glide cancelled".into()));
            }
            match rx.recv_timeout(Duration::from_millis(20)) {
                Ok((stdout_back, Ok(resp))) => {
                    h.stdout = Some(stdout_back);
                    self.last_used_ms.store(now_ms(), Ordering::Release);
                    return Ok(resp);
                }
                Ok((_, Err(e))) => {
                    let _ = h.child.kill(); let _ = h.child.wait(); *guard = None;
                    return Err(DecisionError::Runtime(format!("glide read: {e}")));
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) if std::time::Instant::now() < deadline => continue,
                Err(_) => {
                    let _ = h.child.kill(); let _ = h.child.wait(); *guard = None;
                    return Err(DecisionError::Runtime("glide worker timeout (12s)".into()));
                }
            }
        }
    }
}

impl Scorer for GlideWorker {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        let line = serde_json::to_string(&json!({
            "mode": "choice",
            "state": req.state,
            "instructions": req.instructions,
            "options": req.options,
        }))
        .map_err(|e| DecisionError::Runtime(e.to_string()))?;
        let resp = self.send_and_recv(&line)?;
        serde_json::from_str(&resp).map_err(|e| DecisionError::Runtime(format!("bad glide json: {e}")))
    }

    fn score_noul(&self, req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        let line = serde_json::to_string(&json!({
            "mode": "noul",
            "state": req.state,
            "instructions": req.instructions,
            "true_label": req.true_label,
            "false_label": req.false_label,
        }))
        .map_err(|e| DecisionError::Runtime(e.to_string()))?;
        let resp = self.send_and_recv(&line)?;
        serde_json::from_str(&resp).map_err(|e| DecisionError::Runtime(format!("bad glide json: {e}")))
    }
}
