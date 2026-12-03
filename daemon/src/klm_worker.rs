use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde_json::json;

use crate::workers::warm_model_file;

const KLM_PY_SCRIPT: &str = r#"import json, re, sys, torch
from transformers import AutoModelForCausalLM, AutoTokenizer
from transformers.generation.utils import DeferredStopCheck
DeferredStopCheck.is_supported = staticmethod(lambda *a, **k: False)
model_dir = sys.argv[1]
device = "mps" if torch.backends.mps.is_available() else "cpu"
tok = AutoTokenizer.from_pretrained(model_dir, trust_remote_code=True)
model = AutoModelForCausalLM.from_pretrained(model_dir, trust_remote_code=True).to(device)
model.eval()
for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    req = json.loads(line)
    facts = (req.get("facts") or "")[:1800]
    prompt = f"Summarize the primary purpose of this webpage in one sentence.\nWebpage text: {facts}\nSummary:"
    text = tok.apply_chat_template([{"role": "user", "content": prompt}], tokenize=False, add_generation_prompt=True, enable_thinking=False)
    ids = tok(text, return_tensors="pt").to(device)
    n_in = ids["input_ids"].shape[1]
    with torch.no_grad():
        out = model.generate(**ids, max_new_tokens=45, do_sample=True, temperature=0.1, use_cache=True, pad_token_id=tok.pad_token_id)
    decoded = tok.decode(out[0][n_in:], skip_special_tokens=True)
    if "</think>" in decoded:
        decoded = decoded.split("</think>")[-1]
    summary = re.sub(r"^This webpage\s+", "", decoded.strip().split("\n")[0].strip()).strip()
    print(json.dumps({"summary": summary}), flush=True)
"#;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone)]
pub struct KlmConfig {
    pub python_bin: PathBuf,
    pub model_dir: PathBuf,
    pub script_override: Option<PathBuf>,
    pub backend: String,
    pub idle_timeout: Duration,
}

impl Default for KlmConfig {
    fn default() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let support = PathBuf::from(&home).join("Library/Application Support/Leko");
        let venv_py = support.join("klm-venv/bin/python");
        let python_bin = std::env::var_os("LEKO_KLM_PYTHON")
            .map(PathBuf::from)
            .unwrap_or_else(|| if venv_py.is_file() { venv_py } else { PathBuf::from("python3") });
        let model_dir = std::env::var_os("LEKO_KLM_MODEL_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| support.join("models/klm-1.6-chat"));
        let script_override = std::env::var_os("LEKO_KLM_SCRIPT").map(PathBuf::from);
        let backend = std::env::var("LEKO_SUMMARIZER_BACKEND")
            .unwrap_or_else(|_| "klm".to_string())
            .to_ascii_lowercase();
        let idle_secs: u64 = std::env::var("LEKO_WORKER_IDLE_SECS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(30);
        Self {
            python_bin,
            model_dir,
            script_override,
            backend,
            idle_timeout: Duration::from_secs(idle_secs),
        }
    }
}

struct KlmHandle {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: Option<BufReader<ChildStdout>>,
}

#[derive(Deserialize)]
struct KlmResponse {
    summary: Option<String>,
}

/// Exits-when-idle child worker for `KLM-1.6-Chat` webpage summarization.
pub struct KlmWorker {
    pub cfg: KlmConfig,
    handle: Mutex<Option<KlmHandle>>,
    last_ms: AtomicU64,
    exits: AtomicU64,
    warm_count: AtomicU64,
    stop: AtomicBool,
}

impl KlmWorker {
    pub fn new(cfg: KlmConfig) -> Arc<Self> {
        let worker = Arc::new(Self {
            cfg,
            handle: Mutex::new(None),
            last_ms: AtomicU64::new(now_ms()),
            exits: AtomicU64::new(0),
            warm_count: AtomicU64::new(0),
            stop: AtomicBool::new(false),
        });
        worker.warm_weights();
        Self::spawn_reaper(Arc::clone(&worker));
        worker
    }

    pub fn is_available(&self) -> bool {
        if self.cfg.backend == "lfm3" {
            return false;
        }
        if let Some(ref script) = self.cfg.script_override {
            return script.is_file();
        }
        self.cfg.python_bin.is_file() && self.cfg.model_dir.is_dir()
    }

    pub fn warm_weights(&self) {
        let weights = self.cfg.model_dir.join("model.safetensors");
        if weights.is_file() {
            self.warm_count.fetch_add(1, Ordering::Relaxed);
            let _ = warm_model_file(weights);
        }
    }

    fn spawn_reaper(worker: Arc<Self>) {
        let timeout_ms = worker.cfg.idle_timeout.as_millis() as u64;
        let poll = worker.cfg.idle_timeout.min(Duration::from_millis(50)).max(Duration::from_millis(10));
        std::thread::spawn(move || {
            while !worker.stop.load(Ordering::Relaxed) {
                std::thread::sleep(poll);
                if worker.stop.load(Ordering::Relaxed) {
                    break;
                }
                let now = now_ms();
                if now.saturating_sub(worker.last_ms.load(Ordering::Acquire)) >= timeout_ms {
                    worker.stop();
                }
            }
        });
    }

    pub fn is_running(&self) -> bool { self.handle.lock().unwrap_or_else(|p| p.into_inner()).is_some() }
    pub fn exits(&self) -> u64 { self.exits.load(Ordering::Relaxed) }
    pub fn warm_count(&self) -> u64 { self.warm_count.load(Ordering::Relaxed) }

    pub fn stop(&self) {
        let mut guard = self.handle.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(mut h) = guard.take() {
            drop(h.stdin.take());
            let _ = h.child.kill();
            let _ = h.child.wait();
            self.exits.fetch_add(1, Ordering::Relaxed);
            self.warm_weights();
        }
    }

    fn ensure_started(&self) -> Result<(), String> {
        let mut guard = self.handle.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_some() {
            return Ok(());
        }
        let mut cmd = if let Some(ref script) = self.cfg.script_override {
            Command::new(script)
        } else {
            let mut c = Command::new(&self.cfg.python_bin);
            c.args(["-c", KLM_PY_SCRIPT, &self.cfg.model_dir.display().to_string()]);
            c
        };
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("spawn klm worker: {e}"))?;
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().map(BufReader::new);
        *guard = Some(KlmHandle { child, stdin, stdout });
        self.last_ms.store(now_ms(), Ordering::Release);
        Ok(())
    }

    /// Summarize webpage facts via `KLM-1.6-Chat` (`no_think`), returning `None` on absence or failure.
    pub fn summarize(&self, facts: &str) -> Option<String> {
        if !self.is_available() {
            return None;
        }
        self.ensure_started().ok()?;
        let mut guard = self.handle.lock().unwrap_or_else(|p| p.into_inner());
        let handle = guard.as_mut()?;
        let line = serde_json::to_string(&json!({ "facts": facts })).ok()?;
        if let Some(ref mut stdin) = handle.stdin {
            if writeln!(stdin, "{line}").is_err() || stdin.flush().is_err() {
                let _ = handle.child.kill();
                let _ = handle.child.wait();
                *guard = None;
                return None;
            }
        }
        let mut resp = String::new();
        if let Some(ref mut stdout) = handle.stdout {
            if stdout.read_line(&mut resp).ok().unwrap_or(0) == 0 {
                let _ = handle.child.kill();
                let _ = handle.child.wait();
                *guard = None;
                return None;
            }
        }
        self.last_ms.store(now_ms(), Ordering::Release);
        let parsed: KlmResponse = serde_json::from_str(&resp).ok()?;
        parsed.summary.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }
}

impl Drop for KlmWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.stop();
    }
}
