//! Native isolation client: one `leko-voice --isolation-worker` child keeps the alkove models
//! loaded between turns. Lazy spawn, one request at a time, and one 10 s limit per turn that
//! covers the spawn and the request. Cancel kills the child. Any failure (spawn, load, bad
//! voiceprint, timeout, worker exit, bad reply) lets the turn go on unisolated with one log line,
//! as today's Python path does; this client never starts Python. Every dropped child is reaped.
//! The shared voice idle gate kills the warm child after 300 s without a request, never while a
//! request or prespawn holds a borrow, and push-to-talk start prespawns it so the load overlaps
//! the speech.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, TryLockError};
use std::time::{Duration, Instant};

use crate::dictation::idle_gate::IdleGate;
use crate::dictation::worker_main::quantize_sample;
use crate::dictation::idle_settings::isolation_idle_timeout;
use crate::dictation::worker_main::MAX_SAMPLES;
use crate::isolation::alkove_files::{models_dir, models_present};
use crate::isolation::verdict::to_f32;
use crate::isolation::worker_reply::{cancelled, read_events, wait_event, Event, Failure, TURN_LIMIT};

const SLOT_WAIT: Duration = Duration::from_millis(5);

/// The running worker. Dropping it kills the process and reaps it, so no zombie is left.
pub(super) struct WorkerChild {
    pub(super) child: Child,
    pub(super) stdin: ChildStdin,
    pub(super) events: Receiver<Event>,
    voiceprint: PathBuf,
}

impl Drop for WorkerChild {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// `LEKO_ISOLATION_WORKER_CMD`, else this executable (the worker is `leko-voice --isolation-worker`).
fn default_worker_command() -> PathBuf {
    std::env::var_os("LEKO_ISOLATION_WORKER_CMD")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
        .unwrap_or_else(|| PathBuf::from("leko-voice"))
}

/// Native isolation through one warm worker child.
pub struct IsolationClient {
    worker_cmd: PathBuf,
    models_dir: PathBuf,
    slot: Mutex<Option<WorkerChild>>,
    pid: AtomicU32,
    spawns: AtomicU32,
    last_reply: Mutex<String>,
    gate: IdleGate,
}

impl Default for IsolationClient {
    fn default() -> Self {
        IsolationClient {
            worker_cmd: default_worker_command(),
            models_dir: models_dir(),
            slot: Mutex::new(None),
            pid: AtomicU32::new(0),
            spawns: AtomicU32::new(0),
            last_reply: Mutex::new(String::new()),
            gate: IdleGate::new(isolation_idle_timeout()),
        }
    }
}

impl IsolationClient {
    /// Use this worker command instead of `LEKO_ISOLATION_WORKER_CMD` (tests use the real binary).
    pub fn with_worker_cmd(mut self, cmd: PathBuf) -> Self {
        self.worker_cmd = cmd;
        self
    }

    /// Read the models from this folder instead of `LEKO_ALKOVE_MODELS` or the default.
    pub fn with_models_dir(mut self, dir: PathBuf) -> Self {
        self.models_dir = dir;
        self
    }

    /// Kill the idle worker after this long instead of the 300 s voice timeout (tests).
    pub fn with_idle_timeout(mut self, timeout: Duration) -> Self {
        self.gate = IdleGate::new(timeout);
        self
    }

    pub(super) fn gate(&self) -> &IdleGate {
        &self.gate
    }

    /// Native isolation is on, the support folder exists and all 3 model files exist. A missing
    /// `voiceprint.json` is fine: a fresh install runs ungated until the worker seeds one.
    pub(super) fn ready_for(&self, voiceprint: &Path) -> bool {
        crate::isolation::native_enabled() && voiceprint.parent().is_some_and(Path::is_dir) && models_present(&self.models_dir)
    }

    /// Tell the warm worker whether Kroko heard real words in the last turn (enrollment's text
    /// check, protocol 2). No reply, and a busy or missing worker is skipped.
    pub fn send_text_verdict(&self, text_ok: bool) {
        let Ok(mut slot) = self.acquire_slot(Instant::now() + Duration::from_millis(500), None) else { return };
        let Some(worker) = slot.as_mut() else { return };
        let bytes = [crate::isolation::worker_main::OP_TEXT.to_le_bytes(), u32::from(text_ok).to_le_bytes()].concat();
        if worker.stdin.write_all(&bytes).and_then(|()| worker.stdin.flush()).is_err() {
            self.clear(&mut slot);
        }
    }

    /// How many times the idle gate killed the worker.
    pub fn idle_unloads(&self) -> u64 {
        self.gate.unload_count()
    }

    /// True while a worker child runs or a request or prespawn holds the slot.
    pub fn is_loaded(&self) -> bool {
        match self.slot.try_lock() {
            Ok(slot) => slot.is_some(),
            Err(TryLockError::WouldBlock) => true,
            Err(TryLockError::Poisoned(p)) => p.into_inner().is_some(),
        }
    }

    /// Start the worker in the background when push-to-talk begins, so the model load and hash
    /// check overlap the speech. Does nothing with the kill switch on, without the support folder
    /// or a model file, or when a worker is already loaded. A request that arrives first waits on
    /// the slot for the ready line and never spawns a second worker.
    pub fn prespawn_on_ptt_start(self: &Arc<Self>, support_dir: &Path) {
        let voiceprint = support_dir.join("voiceprint.json");
        if !self.ready_for(&voiceprint) || self.is_loaded() {
            return;
        }
        let me = Arc::clone(self);
        std::thread::spawn(move || {
            let _borrow = me.gate.begin();
            let loaded = match me.acquire_slot(Instant::now() + TURN_LIMIT, None) {
                Ok(mut slot) => {
                    if let Err(Failure::Failed(why, _)) = me.ensure_worker(&mut slot, &voiceprint, Instant::now() + TURN_LIMIT, None) {
                        eprintln!("[leko-voice] isolation prespawn failed: {why}");
                    }
                    slot.is_some()
                }
                Err(_) => me.worker_pid().is_some(),
            };
            me.gate.set_loaded(loaded);
        });
    }

    /// Called from the UI loop. Kills the worker after the idle timeout, never while a request
    /// or prespawn holds a borrow. True if it unloaded.
    pub fn maybe_unload_if_idle(&self) -> bool {
        self.gate.poll_unload(|| {
            let mut slot = self.slot.lock().unwrap_or_else(|p| p.into_inner());
            self.clear(&mut slot);
        })
    }

    /// Process id of the worker child while one runs (also during a request).
    pub fn worker_pid(&self) -> Option<u32> {
        Some(self.pid.load(Ordering::Relaxed)).filter(|p| *p != 0)
    }

    /// How many worker children this client has started.
    pub fn spawn_count(&self) -> u32 {
        self.spawns.load(Ordering::Relaxed)
    }

    /// The last verdict line the worker sent, for logs and tests.
    pub fn last_reply(&self) -> String {
        self.last_reply.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// The slot lock, waiting while another turn holds it but checking `cancel` and the deadline.
    pub(super) fn acquire_slot(&self, deadline: Instant, cancel: Option<&AtomicBool>) -> Result<MutexGuard<'_, Option<WorkerChild>>, Failure> {
        loop {
            match self.slot.try_lock() {
                Ok(slot) => return Ok(slot),
                Err(TryLockError::Poisoned(p)) => return Ok(p.into_inner()),
                Err(TryLockError::WouldBlock) if cancelled(cancel) => return Err(Failure::Cancelled),
                Err(TryLockError::WouldBlock) if Instant::now() >= deadline => {
                    return Err(Failure::Failed("worker busy past the time limit".to_string(), false));
                }
                Err(TryLockError::WouldBlock) => std::thread::sleep(SLOT_WAIT),
            }
        }
    }

    pub(super) fn clear(&self, slot: &mut Option<WorkerChild>) {
        *slot = None;
        self.pid.store(0, Ordering::Relaxed);
    }

    fn spawn(&self, voiceprint: &Path, deadline: Instant, cancel: Option<&AtomicBool>) -> Result<WorkerChild, Failure> {
        let mut child = Command::new(&self.worker_cmd)
            .arg("--isolation-worker")
            .arg("--voiceprint")
            .arg(voiceprint)
            .arg("--models")
            .arg(&self.models_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| Failure::Failed(format!("spawn: {e}"), false))?;
        self.spawns.fetch_add(1, Ordering::Relaxed);
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Failure::Failed("worker pipes missing".to_string(), false));
        };
        let (tx, events) = mpsc::channel();
        std::thread::spawn(move || read_events(stdout, tx));
        let worker = WorkerChild { child, stdin, events, voiceprint: voiceprint.to_path_buf() };
        match wait_event(&worker.events, deadline, cancel)? {
            Event::Ready => Ok(worker),
            Event::Refused(why) => Err(Failure::Failed(format!("worker not ready: {why}"), true)),
            Event::Broken(why) => Err(Failure::Failed(format!("worker not ready: {why}"), true)),
            Event::Turn { .. } => Err(Failure::Failed("worker not ready: verdict before ready".to_string(), true)),
        }
    }

    /// The warm worker for `voiceprint` in `slot`: a worker for another voiceprint is dropped,
    /// a missing one is spawned and waits for its ready line.
    pub(super) fn ensure_worker(&self, slot: &mut Option<WorkerChild>, voiceprint: &Path, deadline: Instant, cancel: Option<&AtomicBool>) -> Result<(), Failure> {
        if slot.as_ref().is_some_and(|w| w.voiceprint != voiceprint) {
            self.clear(slot);
        }
        if slot.is_none() {
            let worker = self.spawn(voiceprint, deadline, cancel)?;
            self.pid.store(worker.child.id(), Ordering::Relaxed);
            *slot = Some(worker);
        }
        Ok(())
    }

    /// Send one request that gets a verdict reply and wait for it. Kills the child on a timeout,
    /// cancel, exit or protocol error; keeps it when it only refused this turn.
    pub(super) fn exchange(&self, slot: &mut Option<WorkerChild>, bytes: &[u8], deadline: Instant, cancel: Option<&AtomicBool>) -> Result<(String, Vec<i16>), Failure> {
        let Some(worker) = slot.as_mut() else { return Err(Failure::Failed("no worker".to_string(), false)) };
        let result = match worker.stdin.write_all(bytes).and_then(|_| worker.stdin.flush()) {
            Err(e) => Err(Failure::Failed(format!("write request: {e}"), true)),
            Ok(()) => match wait_event(&worker.events, deadline, cancel) {
                Ok(Event::Turn { line, audio }) => Ok((line, audio)),
                Ok(Event::Refused(why)) => Err(Failure::Failed(why, false)),
                Ok(Event::Broken(why)) => Err(Failure::Failed(why, true)),
                Ok(Event::Ready) => Err(Failure::Failed("second ready line".to_string(), true)),
                Err(f) => Err(f),
            },
        };
        if matches!(result, Err(Failure::Cancelled) | Err(Failure::Failed(_, true))) {
            self.clear(slot);
        }
        result
    }

    /// One batch request on the warm worker, spawning it first when needed.
    fn request(&self, pcm: &[f32], voiceprint: &Path, deadline: Instant, cancel: Option<&AtomicBool>) -> Result<(String, Vec<i16>), Failure> {
        let mut slot = self.acquire_slot(deadline, cancel)?;
        self.ensure_worker(&mut slot, voiceprint, deadline, cancel)?;
        self.exchange(&mut slot, &request_bytes(None, pcm), deadline, cancel)
    }

    /// Isolate one turn against `support_dir/voiceprint.json`. MATCH replaces `pcm` and returns
    /// true, REJECT returns false, cancel returns false, any failure returns true unchanged.
    pub fn isolate(&self, pcm: &mut Vec<f32>, support_dir: &Path, cancel: Option<&AtomicBool>) -> bool {
        if cancelled(cancel) {
            return false;
        }
        if pcm.len() > MAX_SAMPLES as usize {
            eprintln!("[leko-voice] native isolation skipped, turn goes on unisolated: {} samples is over the limit", pcm.len());
            return true;
        }
        let deadline = Instant::now() + TURN_LIMIT;
        let borrow = self.gate.begin();
        let result = self.request(pcm, &support_dir.join("voiceprint.json"), deadline, cancel);
        self.gate.set_loaded(self.worker_pid().is_some());
        drop(borrow);
        self.conclude(result, pcm)
    }

    /// A turn's result as `isolate` returns it: MATCH replaces `pcm` and gives true, REJECT and
    /// cancel give false, a failure gives true with `pcm` unchanged and one log line.
    pub(super) fn conclude(&self, result: Result<(String, Vec<i16>), Failure>, pcm: &mut Vec<f32>) -> bool {
        match result {
            Ok((line, audio)) => {
                eprintln!("[leko-voice] alkove {line}");
                if let Ok(mut last) = self.last_reply.lock() {
                    last.clone_from(&line);
                }
                let matched = line.starts_with("MATCH ");
                if matched && !audio.is_empty() {
                    *pcm = to_f32(&audio);
                }
                matched
            }
            Err(Failure::Cancelled) => false,
            Err(Failure::Failed(why, _)) => {
                eprintln!("[leko-voice] native isolation failed, turn goes on unisolated: {why}");
                true
            }
        }
    }
}

/// A request's bytes: the u32 sample count and the quantized samples, after `op` for a stream op.
pub(super) fn request_bytes(op: Option<u32>, pcm: &[f32]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(8 + pcm.len() * 2);
    if let Some(op) = op {
        buf.extend_from_slice(&op.to_le_bytes());
    }
    buf.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
    buf.extend(pcm.iter().flat_map(|&s| quantize_sample(s).to_le_bytes()));
    buf
}

/// The one client the UI process uses.
pub fn client() -> &'static Arc<IsolationClient> {
    static CLIENT: OnceLock<Arc<IsolationClient>> = OnceLock::new();
    CLIENT.get_or_init(|| Arc::new(IsolationClient::default()))
}
