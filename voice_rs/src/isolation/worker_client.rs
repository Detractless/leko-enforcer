//! Native isolation client: one `leko-voice --isolation-worker` child keeps the alkove models
//! loaded between turns. Lazy spawn, one request at a time, and one 10 s limit per turn that
//! covers the spawn and the request. Cancel kills the child. Any failure (spawn, load, bad
//! voiceprint, timeout, worker exit, bad reply) lets the turn go on unisolated with one log line,
//! as today's Python path does; this client never starts Python. Every dropped child is reaped.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, TryLockError};
use std::time::{Duration, Instant};

use crate::dictation::oneshot::quantize_sample;
use crate::dictation::worker_main::MAX_SAMPLES;
use crate::isolation::alkove_files::models_dir;
use crate::isolation::verdict::to_f32;

/// Today's limit for one isolation check, spawn included.
pub const TURN_LIMIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(20);
const SLOT_WAIT: Duration = Duration::from_millis(5);

/// What the worker said, as read by the reader thread.
enum Event {
    Ready,
    Turn { line: String, audio: Vec<i16> },
    /// The worker could not judge this turn but is still running.
    Refused(String),
    /// The worker died or broke the protocol.
    Broken(String),
}

enum Failure {
    Cancelled,
    /// Reason, and whether the child must be killed.
    Failed(String, bool),
}

/// The running worker. Dropping it kills the process and reaps it, so no zombie is left.
struct WorkerChild {
    child: Child,
    stdin: ChildStdin,
    events: Receiver<Event>,
    voiceprint: PathBuf,
}

impl Drop for WorkerChild {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split_whitespace().find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
}

/// One reply line, plus its samples after a verdict line.
fn read_event(r: &mut impl BufRead) -> Event {
    let mut line = String::new();
    match r.read_line(&mut line) {
        Ok(0) => return Event::Broken("worker exited".to_string()),
        Err(e) => return Event::Broken(format!("read reply: {e}")),
        Ok(_) => {}
    }
    let line = line.trim_end().to_string();
    if let Some(why) = line.strip_prefix("ERROR ") {
        return Event::Refused(why.to_string());
    }
    if line.starts_with("READY ") {
        return Event::Ready;
    }
    if !line.starts_with("MATCH ") && !line.starts_with("REJECT ") {
        return Event::Broken(format!("bad reply line: {line}"));
    }
    let n = field(&line, "audio").and_then(|v| v.parse::<u32>().ok()).filter(|n| *n <= MAX_SAMPLES);
    let Some(n) = n else { return Event::Broken(format!("bad reply line: {line}")) };
    let mut raw = vec![0u8; n as usize * 2];
    if let Err(e) = r.read_exact(&mut raw) {
        return Event::Broken(format!("reply audio cut short: {e}"));
    }
    let audio = raw.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
    Event::Turn { line, audio }
}

fn read_events(stdout: ChildStdout, tx: Sender<Event>) {
    let mut r = BufReader::new(stdout);
    loop {
        let ev = read_event(&mut r);
        let last = matches!(ev, Event::Broken(_));
        if tx.send(ev).is_err() || last {
            return;
        }
    }
}

fn cancelled(cancel: Option<&AtomicBool>) -> bool {
    cancel.is_some_and(|c| c.load(Ordering::Relaxed))
}

/// Next event before `deadline`, checking `cancel` every 20 ms.
fn wait_event(events: &Receiver<Event>, deadline: Instant, cancel: Option<&AtomicBool>) -> Result<Event, Failure> {
    loop {
        if cancelled(cancel) {
            return Err(Failure::Cancelled);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Failure::Failed(format!("timed out ({} s)", TURN_LIMIT.as_secs()), true));
        }
        match events.recv_timeout(left.min(POLL)) {
            Ok(ev) => return Ok(ev),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err(Failure::Failed("worker exited".to_string(), true)),
        }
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
    fn acquire_slot(&self, deadline: Instant, cancel: Option<&AtomicBool>) -> Result<MutexGuard<'_, Option<WorkerChild>>, Failure> {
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

    fn clear(&self, slot: &mut Option<WorkerChild>) {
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

    /// One request on the warm worker, spawning it first when needed. Kills the child on a
    /// timeout, cancel, exit or protocol error; keeps it when it only refused this turn.
    fn request(&self, pcm: &[f32], voiceprint: &Path, deadline: Instant, cancel: Option<&AtomicBool>) -> Result<(String, Vec<i16>), Failure> {
        let mut slot = self.acquire_slot(deadline, cancel)?;
        if slot.as_ref().is_some_and(|w| w.voiceprint != voiceprint) {
            self.clear(&mut slot);
        }
        if slot.is_none() {
            let worker = self.spawn(voiceprint, deadline, cancel)?;
            self.pid.store(worker.child.id(), Ordering::Relaxed);
            *slot = Some(worker);
        }
        let Some(worker) = slot.as_mut() else { return Err(Failure::Failed("no worker".to_string(), false)) };
        let mut buf = Vec::with_capacity(4 + pcm.len() * 2);
        buf.extend_from_slice(&(pcm.len() as u32).to_le_bytes());
        buf.extend(pcm.iter().flat_map(|&s| quantize_sample(s).to_le_bytes()));
        let result = match worker.stdin.write_all(&buf).and_then(|_| worker.stdin.flush()) {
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
            self.clear(&mut slot);
        }
        result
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
        match self.request(pcm, &support_dir.join("voiceprint.json"), deadline, cancel) {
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

/// The one client the UI process uses.
pub fn client() -> &'static Arc<IsolationClient> {
    static CLIENT: OnceLock<Arc<IsolationClient>> = OnceLock::new();
    CLIENT.get_or_init(|| Arc::new(IsolationClient::default()))
}
