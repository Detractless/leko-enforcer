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
    pub llama_bin: PathBuf,
    pub llama_model: PathBuf,
    pub llama_port: u16,
    pub idle_timeout: Duration,
}

impl Default for WorkerConfig {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let ep_def = if cfg!(all(target_os = "macos", target_arch = "aarch64")) { "metal" } else { "cpu" };
        let glide_ep = std::env::var("LEKO_GLIDE_EP").unwrap_or_else(|_| ep_def.to_string());
        let glide_bin = std::env::var_os("LEKO_GLIDE_BIN").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("glide-eval-cli"));
        let glide_model_dir = std::env::var_os("LEKO_GLIDE_MSI_DIR").or_else(|| std::env::var_os("LEKO_GLIDE_ONNX_DIR")).map(PathBuf::from);
        let glide_warm_file = glide_model_dir.as_ref().map(|d| d.join("glide-0.4b-fp16.glidem")).or_else(|| {
            Some(PathBuf::from(&home).join("Library/Application Support/Leko/models/glide-0.4b-msi/glide-0.4b-fp16.glidem"))
        });
        let llama_bin = std::env::var_os("LEKO_LLAMA_BIN").map(PathBuf::from).unwrap_or_else(|| {
            PathBuf::from("/Users/calibro/.t3/scratch/2026-10-29-based-on-these-documents-what-d76b9ec3/voice-beta/.runtime/llama-b11980/llama-server")
        });
        let llama_model = std::env::var_os("LEKO_LFM3_MODEL").map(PathBuf::from).unwrap_or_else(|| {
            PathBuf::from("/Users/calibro/.t3/scratch/2026-10-29-based-on-these-documents-what-d76b9ec3/voice-beta/models/LFM3-1.7B-Q4_K_M.gguf")
        });
        let idle_secs: u64 = std::env::var("LEKO_WORKER_IDLE_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(30);
        Self {
            glide_bin,
            glide_ep,
            glide_model_dir,
            glide_warm_file,
            llama_bin,
            llama_model,
            llama_port: 18766,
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
    #[serde(default)]
    pub policy_triggered: Option<String>,
}

struct ChildHandle {
    child: Child,
    stdin: Option<std::process::ChildStdin>,
    stdout: Option<BufReader<std::process::ChildStdout>>,
}

/// Exits-when-idle child worker pool for `glide-eval-cli` and `llama-server`.
pub struct WorkerPool {
    pub cfg: WorkerConfig,
    glide: Mutex<Option<ChildHandle>>,
    llama: Mutex<Option<ChildHandle>>,
    glide_last_ms: AtomicU64,
    llama_last_ms: AtomicU64,
    glide_exits: AtomicU64,
    llama_exits: AtomicU64,
    warm_count: AtomicU64,
    stop: AtomicBool,
}

impl WorkerPool {
    pub fn new(cfg: WorkerConfig) -> Arc<Self> {
        let pool = Arc::new(Self {
            cfg,
            glide: Mutex::new(None),
            llama: Mutex::new(None),
            glide_last_ms: AtomicU64::new(now_ms()),
            llama_last_ms: AtomicU64::new(now_ms()),
            glide_exits: AtomicU64::new(0),
            llama_exits: AtomicU64::new(0),
            warm_count: AtomicU64::new(0),
            stop: AtomicBool::new(false),
        });
        pool.warm_all();
        Self::spawn_reaper(Arc::clone(&pool));
        pool
    }

    pub fn warm_all(&self) {
        if let Some(ref p) = self.cfg.glide_warm_file {
            if p.is_file() { self.warm_count.fetch_add(1, Ordering::Relaxed); let _ = warm_model_file(p.clone()); }
        }
        if self.cfg.llama_model.is_file() { self.warm_count.fetch_add(1, Ordering::Relaxed); let _ = warm_model_file(self.cfg.llama_model.clone()); }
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
                if now.saturating_sub(pool.llama_last_ms.load(Ordering::Acquire)) >= timeout_ms {
                    pool.stop_llama();
                }
            }
        });
    }

    pub fn is_glide_running(&self) -> bool { self.glide.lock().unwrap_or_else(|p| p.into_inner()).is_some() }
    pub fn is_llama_running(&self) -> bool { self.llama.lock().unwrap_or_else(|p| p.into_inner()).is_some() }
    pub fn glide_exits(&self) -> u64 { self.glide_exits.load(Ordering::Relaxed) }
    pub fn llama_exits(&self) -> u64 { self.llama_exits.load(Ordering::Relaxed) }
    pub fn warm_count(&self) -> u64 { self.warm_count.load(Ordering::Relaxed) }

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

    pub fn stop_llama(&self) {
        let mut guard = self.llama.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(mut h) = guard.take() {
            let _ = h.child.kill();
            let _ = h.child.wait();
            self.llama_exits.fetch_add(1, Ordering::Relaxed);
            if self.cfg.llama_model.is_file() {
                self.warm_count.fetch_add(1, Ordering::Relaxed);
                let _ = warm_model_file(self.cfg.llama_model.clone());
            }
        }
    }

    /// Pre-spawn `glide-eval-cli` in the background while `llama-server` summarizes.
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
            .stderr(Stdio::null());
        if let Some(ref dir) = self.cfg.glide_model_dir {
            cmd.args(["--model-dir", &dir.display().to_string()]);
        }
        let mut child = cmd.spawn().map_err(|e| format!("spawn glide worker: {e}"))?;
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

    pub fn ensure_llama_started(&self) -> Result<(), String> {
        let mut guard = self.llama.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_some() {
            return Ok(());
        }
        let port_str = self.cfg.llama_port.to_string();
        let child = Command::new(&self.cfg.llama_bin)
            .args([
                "--device",
                "none",
                "-m",
                &self.cfg.llama_model.display().to_string(),
                "--port",
                &port_str,
                "--ctx-size",
                "2048",
                "-s",
                "20261119",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("spawn llama-server: {e}"))?;
        *guard = Some(ChildHandle {
            child,
            stdin: None,
            stdout: None,
        });
        self.llama_last_ms.store(now_ms(), Ordering::Release);
        Ok(())
    }

    pub fn touch_llama(&self) {
        self.llama_last_ms.store(now_ms(), Ordering::Release);
    }
}

impl Drop for WorkerPool {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.stop_glide();
        self.stop_llama();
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
