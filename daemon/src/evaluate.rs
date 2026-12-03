use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::klm_worker::{KlmConfig, KlmWorker};
use crate::workers::{resolve_tesseract_bin, GlideScore, WorkerPool};

const DOMAIN_CACHE_TTL_SECS: u64 = 3600;

/// Map a real `WebsiteVerdict` response to the daemon verdict and triggered category.
pub fn verdict_from_glide(score: &GlideScore) -> (String, Option<String>) {
    let verdict = score.verdict.clone().or_else(|| score.predicted.clone()).unwrap_or_else(|| "ALLOW".to_string());
    if verdict == "BLOCK" {
        let category = score.policy_triggered.clone().filter(|c| !c.is_empty()).unwrap_or_else(|| "nsfw".to_string());
        ("BLOCK".to_string(), Some(category))
    } else {
        ("ALLOW".to_string(), None)
    }
}

#[derive(Debug, Deserialize)]
pub struct EvaluateRequest {
    #[serde(default = "default_url")]
    pub url: String,
    #[serde(default)]
    pub html: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub dom_method: String,
    #[serde(default)]
    pub image_b64: Option<String>,
    #[serde(default)]
    pub force_evaluate: bool,
    #[serde(default)]
    pub is_test: bool,
    #[serde(default)]
    pub chunks: Option<Vec<Value>>,
    #[serde(default)]
    pub total_extracted: usize,
    #[serde(default)]
    pub custom_rules: Vec<String>,
    #[serde(default)]
    pub custom_rule_threshold: Option<f64>,
}

fn default_url() -> String {
    "https://example.com".to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct EvaluationRecord {
    pub url: String,
    pub domain: String,
    pub verdict: String,
    pub policy_triggered: Option<String>,
    pub shadow_mode: bool,
    pub nsfw_overridable: bool,
    pub latency_ms: f64,
    pub cached: bool,
}

pub struct DaemonService {
    pub workers: Arc<WorkerPool>,
    pub klm: Arc<KlmWorker>,
    pub runtime_dir: PathBuf,
    pub extract_mjs: PathBuf,
    domain_cache: Mutex<HashMap<String, (Instant, EvaluationRecord)>>,
    in_flight: Mutex<HashMap<String, Arc<tokio::sync::Notify>>>,
}

impl DaemonService {
    pub fn new(workers: Arc<WorkerPool>, runtime_dir: PathBuf, extract_mjs: PathBuf) -> Self {
        Self::with_klm(workers, KlmWorker::new(KlmConfig::default()), runtime_dir, extract_mjs)
    }

    pub fn with_klm(
        workers: Arc<WorkerPool>,
        klm: Arc<KlmWorker>,
        runtime_dir: PathBuf,
        extract_mjs: PathBuf,
    ) -> Self {
        Self {
            workers,
            klm,
            runtime_dir,
            extract_mjs,
            domain_cache: Mutex::new(HashMap::new()),
            in_flight: Mutex::new(HashMap::new()),
        }
    }

    pub fn eval_log_path(&self, is_test: bool) -> PathBuf {
        let name = if is_test {
            "test_evaluations.jsonl"
        } else {
            "evaluations.jsonl"
        };
        self.runtime_dir.join(name)
    }

    pub fn read_history(&self, limit: usize) -> Vec<Value> {
        let path = self.eval_log_path(false);
        let Ok(raw) = fs::read_to_string(&path) else {
            return Vec::new();
        };
        let mut items: Vec<Value> = raw
            .lines()
            .filter(|l| !l.trim().is_empty())
            .filter_map(|l| serde_json::from_str::<Value>(l).ok())
            .collect();
        if items.len() > limit {
            items = items.split_off(items.len() - limit);
        }
        items
    }

    fn append_record(&self, record: &EvaluationRecord, is_test: bool) {
        let path = self.eval_log_path(is_test);
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
            if let Ok(line) = serde_json::to_string(record) {
                let _ = writeln!(f, "{line}");
            }
        }
    }

    fn extract_page_facts(&self, url: &str, html: &str, fallback_text: &str) -> String {
        if !html.is_empty() && self.extract_mjs.is_file() {
            if let Ok(mut child) = Command::new("node")
                .arg(&self.extract_mjs)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let payload = json!({ "url": url, "html": html }).to_string();
                    let _ = stdin.write_all(payload.as_bytes());
                }
                if let Ok(out) = child.wait_with_output() {
                    if out.status.success() {
                        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        if !s.is_empty() {
                            return s;
                        }
                    }
                }
            }
        }
        fallback_text.to_string()
    }

    fn maybe_ocr(&self, image_b64: Option<&str>, word_count: usize) -> String {
        let Some(b64) = image_b64 else {
            return String::new();
        };
        if word_count >= 30 || b64.trim().is_empty() {
            return String::new();
        }
        let bin = resolve_tesseract_bin();
        let Ok(mut child) = Command::new(bin)
            .args(["stdin", "stdout", "--oem", "1", "-l", "eng"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        else {
            return String::new();
        };
        let _ = child.stdin.take();
        if let Ok(out) = child.wait_with_output() {
            if out.status.success() {
                return String::from_utf8_lossy(&out.stdout).trim().to_string();
            }
        }
        String::new()
    }

    async fn summarize_with_llama(&self, facts: &str) -> Option<String> {
        self.workers.prespawn_glide();
        if !self.workers.cfg.llama_bin.is_file() || !self.workers.cfg.llama_model.is_file() {
            return None;
        }
        if self.workers.ensure_llama_started().is_err() {
            return None;
        }
        let prompt = format!(
            "Summarize the primary purpose of this webpage in one sentence.\nWebpage text: {}\nSummary:",
            facts.chars().take(1800).collect::<String>()
        );
        let url = format!("http://127.0.0.1:{}/completion", self.workers.cfg.llama_port);
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .ok()?;
        let body = json!({
            "prompt": prompt,
            "temperature": 0.1,
            "n_predict": 45,
            "stop": ["\n", "\n\n", "Webpage text:", "Summary:"]
        });
        let resp = client.post(url).json(&body).send().await.ok()?;
        self.workers.touch_llama();
        let parsed: Value = resp.json().await.ok()?;
        parsed
            .get("content")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    /// Evaluate a page through domain cache, in-flight deduplication, summarization, and GLiDE.
    pub async fn evaluate_page(&self, req: EvaluateRequest) -> EvaluationRecord {
        let started = Instant::now();
        let domain = url::Url::parse(&req.url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_else(|| "example.com".to_string());

        if !req.force_evaluate && req.custom_rules.is_empty() {
            let guard = self.domain_cache.lock().unwrap_or_else(|p| p.into_inner());
            if let Some((ts, cached)) = guard.get(&domain) {
                if ts.elapsed() < Duration::from_secs(DOMAIN_CACHE_TTL_SECS) {
                    let mut out = cached.clone();
                    out.cached = true;
                    return out;
                }
            }
        }

        let notify = {
            let mut inflight = self.in_flight.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(existing) = inflight.get(&req.url) {
                Some(Arc::clone(existing))
            } else {
                inflight.insert(req.url.clone(), Arc::new(tokio::sync::Notify::new()));
                None
            }
        };
        if let Some(n) = notify {
            let _ = tokio::time::timeout(Duration::from_secs(30), n.notified()).await;
            let guard = self.domain_cache.lock().unwrap_or_else(|p| p.into_inner());
            if let Some((_, cached)) = guard.get(&domain) {
                let mut out = cached.clone();
                out.cached = true;
                return out;
            }
        }

        let facts = self.extract_page_facts(&req.url, &req.html, &req.text);
        let word_count = facts.split_whitespace().count();
        let ocr = self.maybe_ocr(req.image_b64.as_deref(), word_count);
        let combined = if ocr.is_empty() {
            facts
        } else {
            format!("{facts}\n{ocr}")
        };
        let summary = if combined.trim().len() >= 100 && word_count >= 10 {
            let klm = Arc::clone(&self.klm);
            let facts_for_klm = combined.clone();
            let klm_summary = tokio::task::spawn_blocking(move || klm.summarize(&facts_for_klm))
                .await
                .ok()
                .flatten();
            if let Some(s) = klm_summary {
                s
            } else {
                self.summarize_with_llama(&combined)
                    .await
                    .unwrap_or_else(|| format!("This webpage is {}", req.title))
            }
        } else {
            format!("This webpage is {}", req.title)
        };

        let glide_input = format!("[{} | {domain}] {summary}", req.title);
        let verdict_res = self.workers.score_glide(&json!({
            "mode": "website",
            "text": glide_input,
        }));
        let (mut verdict, mut policy_triggered) = verdict_res
            .map(|score| verdict_from_glide(&score))
            .unwrap_or_else(|_| ("ALLOW".to_string(), None));
        if verdict == "ALLOW" && !req.custom_rules.is_empty() {
            (verdict, policy_triggered) = crate::policy::evaluate_custom_rules(
                &self.workers,
                &glide_input,
                &req.custom_rules,
                req.custom_rule_threshold,
            );
        }

        let record = EvaluationRecord {
            url: req.url.clone(),
            domain: domain.clone(),
            verdict,
            policy_triggered,
            shadow_mode: false,
            nsfw_overridable: false,
            latency_ms: started.elapsed().as_secs_f64() * 1000.0,
            cached: false,
        };
        if req.custom_rules.is_empty() {
            self.domain_cache.lock().unwrap_or_else(|p| p.into_inner()).insert(domain, (Instant::now(), record.clone()));
        }
        if let Some(n) = self
            .in_flight
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&req.url)
        {
            n.notify_waiters();
        }
        self.append_record(&record, req.is_test);
        let _ = SystemTime::now().duration_since(UNIX_EPOCH);
        record
    }

    pub fn evaluate_chunks(&self, chunks: &[Value], total_extracted: usize) -> Value {
        let total = total_extracted.max(chunks.len());
        let flagged_ids: Vec<String> = Vec::new();
        let flagged_count = flagged_ids.len();
        let flag_ratio = if total > 0 {
            flagged_count as f64 / total as f64
        } else {
            0.0
        };
        json!({
            "flagged_ids": flagged_ids,
            "flagged_count": flagged_count,
            "flag_ratio": flag_ratio,
            "escalate_to_block": flagged_count >= 3 || flag_ratio > 0.20,
            "details": [],
        })
    }
}
