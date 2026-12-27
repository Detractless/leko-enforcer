//! Persistent Kroko client: one `leko-voice --stt-worker` child keeps the model loaded between turns.
//! Lazy spawn, one request at a time, 15 s decode timeout (a plain timeout error, no retry).
//! Cancel kills the child. A worker that dies or breaks falls back to a one-turn child for that
//! turn; a missing or bad model file is reported as is. `LEKO_STT_PERSISTENT=0` forces one-turn
//! children. Every child that is dropped is killed and then reaped with `wait`. Push-to-talk
//! start prespawns the worker; the idle gate kills it after `LEKO_STT_IDLE_UNLOAD_SECONDS` (300 s).

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::dictation::idle_gate::IdleGate;
use crate::dictation::idle_settings::speech_idle_timeout;
use crate::dictation::kroko_model_file::model_path;
use crate::dictation::worker_main::{is_silent, quantize_sample, MAX_SAMPLES};
use crate::voice_resample::pad_for_kroko;
use crate::workers::{warm_model_file, SttBackend};

const WORKER_THREADS: &str = "4";
const READY_TIMEOUT: Duration = Duration::from_secs(20);
const DECODE_TIMEOUT: Duration = Duration::from_millis(15_000);
const POLL: Duration = Duration::from_millis(20);
const SLOT_WAIT: Duration = Duration::from_millis(5);

enum WorkerError {
    Cancelled,
    /// No reply in time; the turn ends with this plain message and is not retried.
    TimedOut(String),
    /// The worker said the model cannot load; the message names the file. Not retried.
    NotReady(String),
    /// The worker died or broke; the turn is retried once in a one-turn child.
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

/// False only when `LEKO_STT_PERSISTENT=0`.
pub fn persistent_enabled() -> bool {
    std::env::var("LEKO_STT_PERSISTENT").as_deref() != Ok("0")
}

fn cancelled(cancel: Option<&AtomicBool>) -> bool {
    cancel.is_some_and(|c| c.load(Ordering::Relaxed))
}

/// Next JSON line from the worker, checking `cancel` every 20 ms.
fn wait_json(lines: &Receiver<String>, timeout: Duration, what: &str, cancel: Option<&AtomicBool>) -> Result<Value, WorkerError> {
    let deadline = Instant::now() + timeout;
    loop {
        if cancelled(cancel) {
            return Err(WorkerError::Cancelled);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(WorkerError::TimedOut(format!("speech {what} timed out after {} s", timeout.as_secs())));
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
    let started = Instant::now();
    let ready = wait_json(&worker.lines, READY_TIMEOUT, "model start", cancel)?;
    eprintln!("[stt] worker started at={} start_ms={}", crate::dictation::log_clock(), started.elapsed().as_millis());
    if ready.get("ready") != Some(&Value::Bool(true)) {
        let why = ready.get("error").and_then(Value::as_str).unwrap_or("bad ready line");
        return Err(WorkerError::NotReady(why.to_string()));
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
        let sent = Instant::now();
        let reply = wait_json(&self.lines, DECODE_TIMEOUT, "decode", cancel)?;
        eprintln!("{}", crate::dictation::decode_line(sent.elapsed().as_millis(), &reply));
        match reply.get("text").and_then(Value::as_str) {
            Some(text) => Ok(text.trim().to_string()),
            None => Err(WorkerError::Failed(format!("bad reply: {reply}"))),
        }
    }
}

/// Kroko STT: persistent worker first, a one-turn child as the fallback.
pub struct KrokoSttWorker {
    /// The folder that holds `kroko-asr-xl-en.krokom` (`LEKO_KROKO_MODEL_DIR`).
    pub kroko_model_dir: PathBuf,
    pub warm_count: AtomicU64,
    worker_cmd: PathBuf,
    worker: Mutex<Option<WorkerChild>>,
    gate: IdleGate,
}

impl Default for KrokoSttWorker {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let base = PathBuf::from(home).join("Library/Application Support/Leko/models");
        let kroko_model_dir = std::env::var_os("LEKO_KROKO_MODEL_DIR").map(PathBuf::from).unwrap_or(base);
        Self {
            kroko_model_dir,
            warm_count: AtomicU64::new(0),
            worker_cmd: default_worker_command(),
            worker: Mutex::new(None),
            gate: IdleGate::new(speech_idle_timeout()),
        }
    }
}

impl KrokoSttWorker {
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

    fn warm_model(&self) {
        let file = model_path(&self.kroko_model_dir);
        if file.is_file() {
            self.warm_count.fetch_add(1, Ordering::Relaxed);
            let _ = warm_model_file(file);
        }
    }

    /// How many times the idle gate killed the worker.
    pub fn idle_unloads(&self) -> u64 {
        self.gate.unload_count()
    }

    /// Start the worker in the background when push-to-talk begins, so its model load overlaps
    /// the speech. A request that arrives first waits on the slot and never spawns a second one.
    pub fn prespawn_on_ptt_start(self: &Arc<Self>) {
        if !persistent_enabled() || self.is_loaded() {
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
                        Err(WorkerError::Failed(e) | WorkerError::NotReady(e) | WorkerError::TimedOut(e)) => eprintln!("[stt] prespawn failed: {e}"),
                        Err(WorkerError::Cancelled) => {}
                    }
                }
                slot.is_some()
            };
            me.gate.set_loaded(loaded);
        });
    }

    /// Called from the UI loop. Kills the worker after the idle timeout, never while a request
    /// or prespawn holds a borrow, then re-warms the model file. True if it unloaded.
    pub fn maybe_unload_if_idle(&self) -> bool {
        let unloaded = self.gate.poll_unload(|| drop(self.slot().take()));
        if unloaded {
            self.warm_model();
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

    /// Decode in a child that lives for this turn only; dropping it kills and reaps it.
    fn one_turn_decode(&self, pcm: &[f32], cancel: Option<&AtomicBool>) -> Result<String, WorkerError> {
        let mut worker = spawn_worker(&self.worker_cmd, &self.kroko_model_dir, cancel)?;
        worker.decode(pcm, cancel)
    }

    fn kroko(&self, pcm: &[f32], cancel: Option<&AtomicBool>) -> Result<String, String> {
        if cancelled(cancel) {
            return Err("stt cancelled".to_string());
        }
        if is_silent(pcm) {
            return Ok(String::new());
        }
        // Kroko hears 250 ms of silence on each side; the split and the speaker gate never do.
        let padded = pad_for_kroko(pcm);
        let pcm = padded.as_slice();
        let mut result = Err(WorkerError::Failed("persistent worker is off or the clip is too long".to_string()));
        if persistent_enabled() && pcm.len() <= MAX_SAMPLES as usize {
            result = self.persistent_decode(pcm, cancel);
            if let Err(WorkerError::Failed(e)) = &result {
                eprintln!("[stt] persistent worker failed, one-turn child for this turn: {e}");
            }
        }
        if let Err(WorkerError::Failed(_)) = result {
            result = self.one_turn_decode(pcm, cancel);
        }
        result.map_err(|e| match e {
            WorkerError::Cancelled => "stt worker cancelled".to_string(),
            WorkerError::TimedOut(m) | WorkerError::NotReady(m) | WorkerError::Failed(m) => m,
        })
    }
}

impl SttBackend for KrokoSttWorker {
    fn transcribe_primary(&self, audio_16k: &[f32]) -> Result<String, String> {
        self.kroko(audio_16k, None)
    }
    fn transcribe_primary_cancellable(&self, audio_16k: &[f32], cancel: &AtomicBool) -> Result<String, String> {
        self.kroko(audio_16k, Some(cancel))
    }
    /// True while a worker child is loaded (or busy with a request).
    fn is_loaded(&self) -> bool {
        match self.worker.try_lock() {
            Ok(slot) => slot.is_some(),
            Err(TryLockError::WouldBlock) => true,
            Err(TryLockError::Poisoned(p)) => p.into_inner().is_some(),
        }
    }
    /// Kill and reap the worker child, then re-warm the model file as before.
    fn unload(&self) {
        drop(self.slot().take());
        self.gate.set_loaded(false);
        self.warm_model();
    }
    /// Keep a loaded worker for the next turn; with no child, behave as the old per-turn unload.
    fn finish_turn(&self) {
        if !self.is_loaded() {
            self.unload();
        }
    }
}
