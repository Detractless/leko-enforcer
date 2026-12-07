//! Persistent Kroko client: one `leko-voice --stt-worker` child keeps the model loaded between turns.
//! Lazy spawn, one request at a time, 15 s decode timeout. Cancel kills the child. Any start or
//! decode failure falls back to the one-shot path for that turn. `LEKO_STT_PERSISTENT=0` forces
//! one-shot. Every child that is dropped is killed and then reaped with `wait`. Push-to-talk start
//! prespawns the worker; the idle gate kills it after `LEKO_STT_IDLE_UNLOAD_SECONDS` (300 s).

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::dictation::idle_gate::IdleGate;
use crate::dictation::oneshot::{quantize_sample, run_sherpa_offline, run_sherpa_offline_cancellable};
use crate::dictation::worker_main::MAX_SAMPLES;
use crate::workers::{now_ms, warm_model_file, SttBackend};

const WORKER_THREADS: &str = "4";
const READY_TIMEOUT: Duration = Duration::from_secs(20);
const DECODE_TIMEOUT: Duration = Duration::from_millis(15_000);
const POLL: Duration = Duration::from_millis(20);
const SLOT_WAIT: Duration = Duration::from_millis(5);

enum WorkerError {
    Cancelled,
    Failed(String),
}

/// The running worker. Dropping it kills the process and reaps it, so no zombie is left.
struct WorkerChild {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
}

impl Drop for WorkerChild {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// `LEKO_STT_WORKER_CMD`, else this executable (the worker is `leko-voice --stt-worker`).
fn default_worker_command() -> PathBuf {
    std::env::var_os("LEKO_STT_WORKER_CMD")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
        .unwrap_or_else(|| PathBuf::from("leko-voice"))
}

/// `LEKO_STT_IDLE_UNLOAD_SECONDS`, else 300 s, the same as the Glide worker.
pub fn default_idle_timeout() -> Duration {
    let secs = std::env::var("LEKO_STT_IDLE_UNLOAD_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(300);
    Duration::from_secs(secs)
}

/// False only when `LEKO_STT_PERSISTENT=0`.
pub fn persistent_enabled() -> bool {
    std::env::var("LEKO_STT_PERSISTENT").as_deref() != Ok("0")
}

fn cancelled(cancel: Option<&AtomicBool>) -> bool {
    cancel.is_some_and(|c| c.load(Ordering::Relaxed))
}

/// Next JSON line from the worker, checking `cancel` every 20 ms.
fn wait_json(lines: &Receiver<String>, timeout: Duration, cancel: Option<&AtomicBool>) -> Result<Value, WorkerError> {
    let deadline = Instant::now() + timeout;
    loop {
        if cancelled(cancel) {
            return Err(WorkerError::Cancelled);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(WorkerError::Failed(format!("no reply in {} ms", timeout.as_millis())));
        }
        match lines.recv_timeout(left.min(POLL)) {
            Ok(line) => {
                if let Ok(v) = serde_json::from_str::<Value>(&line) {
                    return Ok(v);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err(WorkerError::Failed("worker exited".to_string())),
        }
    }
}

fn spawn_worker(cmd: &Path, model_dir: &Path, cancel: Option<&AtomicBool>) -> Result<WorkerChild, WorkerError> {
    let mut child = Command::new(cmd)
        .arg("--stt-worker")
        .arg("--model-dir")
        .arg(model_dir)
        .args(["--threads", WORKER_THREADS])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| WorkerError::Failed(format!("spawn: {e}")))?;
    let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(WorkerError::Failed("worker pipes missing".to_string()));
    };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let worker = WorkerChild { child, stdin, lines: rx };
    let ready = wait_json(&worker.lines, READY_TIMEOUT, cancel)?;
    if ready.get("ready") != Some(&Value::Bool(true)) {
        let why = ready.get("error").and_then(Value::as_str).unwrap_or("bad ready line");
        return Err(WorkerError::Failed(format!("not ready: {why}")));
    }
    Ok(worker)
}

impl WorkerChild {
    fn decode(&mut self, pcm: &[f32], cancel: Option<&AtomicBool>) -> Result<String, WorkerError> {
        let mut buf = Vec::with_capacity(4 + pcm.len() * 2);
        buf.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
        for &s in pcm {
            buf.extend_from_slice(&quantize_sample(s).to_le_bytes());
        }
        self.stdin
            .write_all(&buf)
            .and_then(|_| self.stdin.flush())
            .map_err(|e| WorkerError::Failed(format!("write request: {e}")))?;
        let reply = wait_json(&self.lines, DECODE_TIMEOUT, cancel)?;
        match reply.get("text").and_then(Value::as_str) {
            Some(text) => Ok(text.trim().to_string()),
            None => Err(WorkerError::Failed(format!("bad reply: {reply}"))),
        }
    }
}

/// Kroko STT: persistent worker first, one-shot `sherpa-onnx-offline` as the fallback.
/// Parakeet retry stays one-shot.
pub struct SherpaOnnxSttWorker {
    pub kroko_model_dir: PathBuf,
    pub parakeet_model_dir: PathBuf,
    pub warm_count: AtomicU64,
    worker_cmd: PathBuf,
    worker: Mutex<Option<WorkerChild>>,
    gate: IdleGate,
}

impl Default for SherpaOnnxSttWorker {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let base = PathBuf::from(home).join("Library/Application Support/Leko/models");
        let kroko_model_dir = std::env::var_os("LEKO_KROKO_MODEL_DIR").map(PathBuf::from).unwrap_or_else(|| base.join("kroko-asr-xl-en-offline"));
        let parakeet_model_dir = std::env::var_os("LEKO_PARAKEET_MODEL_DIR").map(PathBuf::from).unwrap_or_else(|| base.join("parakeet-tdt-0.6b-v2-int8"));
        Self {
            kroko_model_dir,
            parakeet_model_dir,
            warm_count: AtomicU64::new(0),
            worker_cmd: default_worker_command(),
            worker: Mutex::new(None),
            gate: IdleGate::new(default_idle_timeout()),
        }
    }
}

impl SherpaOnnxSttWorker {
    /// Use this worker command instead of `LEKO_STT_WORKER_CMD` (tests point it at a mock).
    pub fn with_worker_cmd(mut self, cmd: PathBuf) -> Self {
        self.worker_cmd = cmd;
        self
    }

    /// Idle time before the loaded worker is killed; zero never unloads.
    pub fn with_idle_timeout(mut self, timeout: Duration) -> Self {
        self.gate = IdleGate::new(timeout);
        self
    }

    fn slot(&self) -> MutexGuard<'_, Option<WorkerChild>> {
        self.worker.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The slot lock, waiting while a prespawn holds it but checking `cancel` every 5 ms.
    fn acquire_slot(&self, cancel: Option<&AtomicBool>) -> Result<MutexGuard<'_, Option<WorkerChild>>, WorkerError> {
        loop {
            match self.worker.try_lock() {
                Ok(slot) => return Ok(slot),
                Err(TryLockError::Poisoned(p)) => return Ok(p.into_inner()),
                Err(TryLockError::WouldBlock) if cancelled(cancel) => return Err(WorkerError::Cancelled),
                Err(TryLockError::WouldBlock) => std::thread::sleep(SLOT_WAIT),
            }
        }
    }

    fn model_ready(&self) -> bool {
        let dir = &self.kroko_model_dir;
        dir.join("tokens.txt").is_file() && dir.join("encoder.onnx").is_file()
    }

    fn warm_encoder(&self) {
        let enc = self.kroko_model_dir.join("encoder.onnx");
        if enc.is_file() {
            self.warm_count.fetch_add(1, Ordering::Relaxed);
            let _ = warm_model_file(enc);
        }
    }

    /// How many times the idle gate killed the worker.
    pub fn idle_unloads(&self) -> u64 {
        self.gate.unload_count()
    }

    /// Start the worker in the background when push-to-talk begins, so its model load overlaps
    /// the speech. A request that arrives first waits on the slot and never spawns a second one.
    pub fn prespawn_on_ptt_start(self: &Arc<Self>) {
        if !persistent_enabled() || !self.model_ready() || self.is_loaded() {
            return;
        }
        let me = Arc::clone(self);
        std::thread::spawn(move || {
            let _borrow = me.gate.begin();
            let loaded = {
                let mut slot = me.slot();
                if slot.is_none() {
                    match spawn_worker(&me.worker_cmd, &me.kroko_model_dir, None) {
                        Ok(w) => *slot = Some(w),
                        Err(WorkerError::Failed(e)) => eprintln!("[stt] prespawn failed: {e}"),
                        Err(WorkerError::Cancelled) => {}
                    }
                }
                slot.is_some()
            };
            me.gate.set_loaded(loaded);
        });
    }

    /// Called from the UI loop. Kills the worker after the idle timeout, never while a request
    /// or prespawn holds a borrow, then re-warms the encoder file. True if it unloaded.
    pub fn maybe_unload_if_idle(&self) -> bool {
        let unloaded = self.gate.poll_unload(|| drop(self.slot().take()));
        if unloaded {
            self.warm_encoder();
        }
        unloaded
    }

    /// Process id of the loaded worker child, if any.
    pub fn worker_pid(&self) -> Option<u32> {
        self.slot().as_ref().map(|w| w.child.id())
    }

    /// Lock order: the gate lock is never taken while the slot lock is held.
    fn persistent_decode(&self, pcm: &[f32], cancel: Option<&AtomicBool>) -> Result<String, WorkerError> {
        let _borrow = self.gate.begin();
        let (result, loaded) = {
            let mut slot = self.acquire_slot(cancel)?;
            if slot.is_none() {
                match spawn_worker(&self.worker_cmd, &self.kroko_model_dir, cancel) {
                    Ok(w) => *slot = Some(w),
                    Err(e) => {
                        drop(slot);
                        self.gate.set_loaded(false);
                        return Err(e);
                    }
                }
            }
            let result = slot.as_mut().map_or(Err(WorkerError::Failed("no worker".to_string())), |w| w.decode(pcm, cancel));
            if result.is_err() {
                *slot = None;
            }
            (result, slot.is_some())
        };
        self.gate.set_loaded(loaded);
        result
    }

    fn kroko(&self, pcm: &[f32], cancel: Option<&AtomicBool>) -> Result<String, String> {
        if cancelled(cancel) {
            return Err("stt cancelled".to_string());
        }
        if pcm.is_empty() {
            return Ok(String::new());
        }
        if persistent_enabled() && self.model_ready() && pcm.len() <= MAX_SAMPLES as usize {
            match self.persistent_decode(pcm, cancel) {
                Ok(text) => return Ok(text),
                Err(WorkerError::Cancelled) => return Err("stt worker cancelled".to_string()),
                Err(WorkerError::Failed(e)) => eprintln!("[stt] persistent worker failed, one-shot for this turn: {e}"),
            }
        }
        run_sherpa_offline_cancellable(&self.kroko_model_dir, pcm, now_ms(), cancel)
    }
}

impl SttBackend for SherpaOnnxSttWorker {
    fn transcribe_primary(&self, audio_16k: &[f32]) -> Result<String, String> {
        self.kroko(audio_16k, None)
    }
    fn transcribe_parakeet_retry(&self, audio_16k: &[f32]) -> Result<String, String> {
        if std::env::var("LEKO_PARAKEET_AUTO_RETRY").as_deref() == Ok("0") { return Ok(String::new()); }
        run_sherpa_offline(&self.parakeet_model_dir, audio_16k, now_ms())
    }
    fn transcribe_primary_cancellable(&self, audio_16k: &[f32], cancel: &AtomicBool) -> Result<String, String> {
        self.kroko(audio_16k, Some(cancel))
    }
    fn transcribe_parakeet_retry_cancellable(&self, audio_16k: &[f32], cancel: &AtomicBool) -> Result<String, String> {
        if std::env::var("LEKO_PARAKEET_AUTO_RETRY").as_deref() == Ok("0") { return Ok(String::new()); }
        run_sherpa_offline_cancellable(&self.parakeet_model_dir, audio_16k, now_ms(), Some(cancel))
    }
    /// True while a worker child is loaded (or busy with a request).
    fn is_loaded(&self) -> bool {
        match self.worker.try_lock() {
            Ok(slot) => slot.is_some(),
            Err(TryLockError::WouldBlock) => true,
            Err(TryLockError::Poisoned(p)) => p.into_inner().is_some(),
        }
    }
    /// Kill and reap the worker child, then re-warm 1 MiB of the encoder as before.
    fn unload(&self) {
        drop(self.slot().take());
        self.gate.set_loaded(false);
        self.warm_encoder();
    }
    /// Keep a loaded worker for the next turn; with no child, behave as the old per-turn unload.
    fn finish_turn(&self) {
        if !self.is_loaded() {
            self.unload();
        }
    }
}
