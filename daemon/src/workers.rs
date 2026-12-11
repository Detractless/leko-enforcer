use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const WARM_BUF_BYTES: usize = 1 << 20;

#[cfg(target_os = "macos")]
extern "C" {
    fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut u8) -> i32;
}

/// Measure current process physical footprint in bytes (`ri_phys_footprint` on macOS).
pub fn process_phys_footprint_bytes() -> u64 {
    #[cfg(target_os = "macos")]
    {
        let mut buf = [0u8; 296];
        if unsafe { proc_pid_rusage(std::process::id() as i32, 4, buf.as_mut_ptr()) } == 0 {
            if let Ok(bytes) = buf[72..80].try_into() {
                return u64::from_ne_bytes(bytes);
            }
        }
        0
    }
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|s| {
                s.lines().find_map(|l| {
                    l.strip_prefix("VmRSS:")?
                        .split_whitespace()
                        .next()?
                        .parse::<u64>()
                        .ok()
                        .map(|kb| kb * 1024)
                })
            })
            .unwrap_or(0)
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        0
    }
}

/// Stream a model file sequentially through a 1 MiB buffer on a background thread to warm OS page cache.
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

#[derive(Debug, Clone)]
pub struct WorkerConfig {
    pub glide_bin: PathBuf,
    pub glide_ep: String,
    pub glide_model_dir: Option<PathBuf>,
    pub glide_warm_file: Option<PathBuf>,
    pub idle_timeout: Duration,
}

impl Default for WorkerConfig {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let ep_def = if cfg!(all(target_os = "macos", target_arch = "aarch64")) { "metal" } else { "cpu" };
        let glide_ep = std::env::var("LEKO_GLIDE_EP").unwrap_or_else(|_| ep_def.to_string());
        let glide_bin = std::env::var_os("LEKO_GLIDE_BIN").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("glide-eval-cli"));
        let glide_model_dir = std::env::var_os("LEKO_GLIDE_MSI_DIR").or_else(|| std::env::var_os("LEKO_GLIDE_ONNX_DIR")).map(PathBuf::from);
        // Warm the file the worker's loader will open (the v3 q8 file in a v3-only folder).
        let ep = leko_glide::ExecutionProvider::parse(&glide_ep).unwrap_or(leko_glide::ExecutionProvider::Cpu);
        let warm_dir = glide_model_dir.clone().or_else(|| {
            Some(PathBuf::from(&home).join("Library/Application Support/Leko/models/glide-0.4b-msi"))
        });
        let glide_warm_file = warm_dir.map(|d| leko_glide::model_file_to_open(&d, ep));
        let idle_secs: u64 = std::env::var("LEKO_WORKER_IDLE_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(30);
        Self {
            glide_bin,
            glide_ep,
            glide_model_dir,
            glide_warm_file,
            idle_timeout: Duration::from_secs(idle_secs),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GlideScore {
    #[serde(default)]
    pub predicted: Option<String>,
    #[serde(default)]
    pub probabilities: Option<serde_json::Map<String, serde_json::Value>>,
    #[serde(default)]
    pub noul: Option<f64>,
    #[serde(default)]
    pub verdict: Option<String>,
    #[serde(default, alias = "rule_triggered")]
    pub policy_triggered: Option<String>,
    /// `custom_rules` mode: index of the first rule that blocked.
    #[serde(default)]
    pub blocked_index: Option<usize>,
}

struct ChildHandle {
    child: Child,
    stdin: Option<std::process::ChildStdin>,
    stdout: Option<BufReader<std::process::ChildStdout>>,
}

/// Exits-when-idle child worker pool for `glide-eval-cli`.
pub struct WorkerPool {
    pub cfg: WorkerConfig,
    glide: Mutex<Option<ChildHandle>>,
    glide_last_ms: AtomicU64,
    glide_exits: AtomicU64,
    warm_count: AtomicU64,
    stop: AtomicBool,
    /// The last lines the GLiDE worker wrote to its error output, also passed on to ours.
    worker_log: Arc<Mutex<Vec<String>>>,
}

/// Passes each line the worker writes to its error output on to the daemon's error output,
/// naming the model folder, and keeps the last 20 lines.
fn forward_worker_stderr(err: std::process::ChildStderr, folder: &str, log: &Mutex<Vec<String>>) {
    for line in BufReader::new(err).lines().map_while(Result::ok) {
        let msg = format!("leko-daemon: glide worker (model folder {folder}): {line}");
        eprintln!("{msg}");
        let mut kept = log.lock().unwrap_or_else(|p| p.into_inner());
        if kept.len() >= 20 {
            kept.remove(0);
        }
        kept.push(msg);
    }
}

impl WorkerPool {
    pub fn new(cfg: WorkerConfig) -> Arc<Self> {
        let pool = Arc::new(Self {
            cfg,
            glide: Mutex::new(None),
            glide_last_ms: AtomicU64::new(now_ms()),
            glide_exits: AtomicU64::new(0),
            warm_count: AtomicU64::new(0),
            stop: AtomicBool::new(false),
            worker_log: Arc::new(Mutex::new(Vec::new())),
        });
        pool.warm_all();
        Self::spawn_reaper(Arc::clone(&pool));
        pool
    }

    pub fn warm_all(&self) {
        if let Some(ref p) = self.cfg.glide_warm_file {
            if p.is_file() { self.warm_count.fetch_add(1, Ordering::Relaxed); let _ = warm_model_file(p.clone()); }
        }
    }

    fn spawn_reaper(pool: Arc<Self>) {
        let timeout_ms = pool.cfg.idle_timeout.as_millis() as u64;
        let poll = pool.cfg.idle_timeout.min(Duration::from_millis(50)).max(Duration::from_millis(10));
        std::thread::spawn(move || {
            while !pool.stop.load(Ordering::Relaxed) {
                std::thread::sleep(poll);
                if pool.stop.load(Ordering::Relaxed) {
                    break;
                }
                let now = now_ms();
                if now.saturating_sub(pool.glide_last_ms.load(Ordering::Acquire)) >= timeout_ms {
                    pool.stop_glide();
                }
            }
        });
    }

    pub fn is_glide_running(&self) -> bool { self.glide.lock().unwrap_or_else(|p| p.into_inner()).is_some() }
    pub fn glide_exits(&self) -> u64 { self.glide_exits.load(Ordering::Relaxed) }
    pub fn warm_count(&self) -> u64 { self.warm_count.load(Ordering::Relaxed) }
    /// The worker error lines passed on to the daemon's error output, oldest first.
    pub fn glide_worker_log(&self) -> Vec<String> { self.worker_log.lock().unwrap_or_else(|p| p.into_inner()).clone() }

    pub fn stop_glide(&self) {
        let mut guard = self.glide.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(mut h) = guard.take() {
            drop(h.stdin.take());
            let _ = h.child.kill();
            let _ = h.child.wait();
            self.glide_exits.fetch_add(1, Ordering::Relaxed);
            if let Some(ref p) = self.cfg.glide_warm_file {
                if p.is_file() {
                    self.warm_count.fetch_add(1, Ordering::Relaxed);
                    let _ = warm_model_file(p.clone());
                }
            }
        }
    }

    /// Pre-spawn `glide-eval-cli` in the background while page facts are extracted.
    pub fn prespawn_glide(self: &Arc<Self>) {
        let pool = Arc::clone(self);
        std::thread::spawn(move || {
            let _ = pool.ensure_glide_started();
        });
    }

    pub fn ensure_glide_started(&self) -> Result<(), String> {
        let mut guard = self.glide.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_some() {
            return Ok(());
        }
        let mut cmd = Command::new(&self.cfg.glide_bin);
        cmd.args(["--ep", &self.cfg.glide_ep, "--no-sha"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(ref dir) = self.cfg.glide_model_dir {
            cmd.args(["--model-dir", &dir.display().to_string()]);
        }
        let mut child = cmd.spawn().map_err(|e| format!("spawn glide worker: {e}"))?;
        if let Some(err) = child.stderr.take() {
            let log = Arc::clone(&self.worker_log);
            let folder = self.cfg.glide_model_dir.as_ref().map_or_else(|| "default".to_string(), |d| d.display().to_string());
            std::thread::spawn(move || forward_worker_stderr(err, &folder, &log));
        }
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().map(BufReader::new);
        *guard = Some(ChildHandle {
            child,
            stdin,
            stdout,
        });
        self.glide_last_ms.store(now_ms(), Ordering::Release);
        Ok(())
    }

    pub fn score_glide(&self, req: &serde_json::Value) -> Result<GlideScore, String> {
        self.ensure_glide_started()?;
        let mut guard = self.glide.lock().unwrap_or_else(|p| p.into_inner());
        let handle = guard.as_mut().ok_or("glide worker missing")?;
        let line = serde_json::to_string(req).map_err(|e| e.to_string())?;
        if let Some(ref mut stdin) = handle.stdin {
            writeln!(stdin, "{line}").map_err(|e| e.to_string())?;
            stdin.flush().map_err(|e| e.to_string())?;
        }
        let mut resp = String::new();
        if let Some(ref mut stdout) = handle.stdout {
            let n = stdout.read_line(&mut resp).map_err(|e| e.to_string())?;
            if n == 0 {
                *guard = None;
                return Err("glide worker exited unexpectedly".to_string());
            }
        }
        self.glide_last_ms.store(now_ms(), Ordering::Release);
        serde_json::from_str(&resp).map_err(|e| format!("invalid glide worker json: {e}"))
    }
}

impl Drop for WorkerPool {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.stop_glide();
    }
}

/// Resolve `tesseract` via `LEKO_TESSERACT_BIN`, `PATH`, or `/opt/homebrew/bin/tesseract`.
pub fn resolve_tesseract_bin() -> PathBuf {
    if let Ok(v) = std::env::var("LEKO_TESSERACT_BIN") {
        if !v.trim().is_empty() {
            return PathBuf::from(v);
        }
    }
    let fallback = Path::new("/opt/homebrew/bin/tesseract");
    if cfg!(target_os = "macos") && fallback.is_file() {
        return fallback.to_path_buf();
    }
    PathBuf::from("tesseract")
}
