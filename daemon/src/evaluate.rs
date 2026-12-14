use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::custom_rules::rules_file::{zone_from_env, ActiveRules, RulesFile};
use crate::custom_rules::{merge_rules, rules_hash, score_rules, with_passes, RulesOutcome};
use crate::live_cache::in_flight::{wait_for, Flight, InFlight, Waited, WAIT_LIMIT};
use crate::live_cache::usage_log::page_log::append_line;
use crate::live_cache::{CachedVerdict, PageKey, VerdictCache};
use crate::page_facts::page_facts_line;
use crate::site_routes::section_match::{blocking_section, section_record};
use crate::site_routes::usage_site::active_site::ActiveSite;
use crate::site_routes::with_route;
use crate::workers::{resolve_tesseract_bin, GlideScore, WorkerPool};

/// Longest text sent to GLiDE for one page, counted in characters, prefix included.
pub const GLIDE_INPUT_MAX_CHARS: usize = 1800;

/// Build the one-step GLiDE input: `[title | domain] facts`, or the title sentence for near-empty pages.
pub fn glide_input_for(title: &str, domain: &str, facts: &str, word_count: usize) -> String {
    let facts = facts.trim();
    let body = if facts.len() >= 100 && word_count >= 10 {
        facts.to_string()
    } else {
        format!("This webpage is {title}")
    };
    format!("[{title} | {domain}] {body}").chars().take(GLIDE_INPUT_MAX_CHARS).collect()
}

/// The page text glide's input is built from: the page facts line made in Rust when html came,
/// else the caller's text.
pub fn page_facts_for(url: &str, html: &str, text: &str) -> String {
    if html.is_empty() {
        text.to_string()
    } else {
        page_facts_line(url, html)
    }
}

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

impl EvaluationRecord {
    /// What `/api/evaluate` sends: every old key, plus `rule_triggered` with the same value.
    pub fn to_json(&self) -> Value {
        let mut value = serde_json::to_value(self).unwrap_or_else(|_| json!({}));
        if let Some(object) = value.as_object_mut() {
            object.insert("rule_triggered".to_string(), json!(self.policy_triggered));
        }
        value
    }
}

pub struct DaemonService {
    pub workers: Arc<WorkerPool>,
    pub runtime_dir: PathBuf,
    pub rules_file: RulesFile,
    /// The last web page judged, for `/api/active-site`.
    pub active_site: ActiveSite,
    cache: Mutex<VerdictCache>,
    in_flight: InFlight<EvaluationRecord>,
}

fn elapsed_ms(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1000.0
}

impl DaemonService {
    /// `rules_path: None` means no live rules file; only caller rules apply.
    pub fn new(workers: Arc<WorkerPool>, runtime_dir: PathBuf, rules_path: Option<PathBuf>) -> Self {
        Self {
            workers,
            runtime_dir,
            rules_file: RulesFile::new(rules_path, zone_from_env()),
            active_site: ActiveSite::default(),
            cache: Mutex::new(VerdictCache::new()),
            in_flight: InFlight::new(),
        }
    }

    /// Pages being judged right now (in-flight dedupe keys).
    pub fn in_flight_len(&self) -> usize {
        self.in_flight.len()
    }

    /// Verdicts held in the cache.
    pub fn cached_pages(&self) -> usize {
        self.cache.lock().unwrap_or_else(|p| p.into_inner()).slot_count()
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
        if let Ok(line) = serde_json::to_string(record) {
            append_line(&self.eval_log_path(is_test), &line);
        }
    }

    fn maybe_ocr(&self, image_b64: Option<&str>, word_count: usize) -> String {
        let Some(b64) = image_b64 else {
            return String::new();
        };
        if word_count >= 30 || b64.trim().is_empty() {
            return String::new();
        }
        self.workers.prespawn_glide();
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

    /// With nothing enabled (no rules, no packs) every page is allowed and glide is not called.
    /// The website check runs only for the nsfw and streaming packs that are on, and only their
    /// trees; a block there is final, so no allow pack can undo it. The other active packs and
    /// the custom rules then go in one batch. The bool is true when the verdict may be cached.
    fn judge(&self, glide_input: &str, rules: &ActiveRules) -> (String, Option<String>, bool) {
        if rules.rules.is_empty() && rules.packs.is_empty() {
            return ("ALLOW".to_string(), None, true);
        }
        let (safety, other_packs): (Vec<String>, Vec<String>) =
            rules.packs.iter().cloned().partition(|id| matches!(id.as_str(), "nsfw" | "streaming"));
        let mut website_ok = true;
        if !safety.is_empty() {
            let website = self.workers.score_glide(&json!({ "mode": "website", "text": glide_input, "trees": safety }));
            website_ok = website.is_ok();
            let (verdict, policy_triggered) =
                website.map(|score| verdict_from_glide(&score)).unwrap_or_else(|_| ("ALLOW".to_string(), None));
            if verdict != "ALLOW" {
                return (verdict, policy_triggered, website_ok);
            }
        }
        match score_rules(&self.workers, glide_input, &rules.rules, &other_packs) {
            RulesOutcome::Allow => ("ALLOW".to_string(), None, website_ok),
            RulesOutcome::Block(category) => ("BLOCK".to_string(), Some(category), website_ok),
            RulesOutcome::Failed => ("ALLOW".to_string(), None, false),
        }
    }

    /// Judge the page, store a cacheable verdict and log it. Returns the record and whether it was cacheable.
    fn run_page(&self, req: &EvaluateRequest, key: &PageKey, glide_input: &str, rules: &ActiveRules, started: Instant) -> (EvaluationRecord, bool) {
        let (verdict, policy_triggered, cacheable) = self.judge(glide_input, rules);
        if cacheable {
            let mut cache = self.cache.lock().unwrap_or_else(|p| p.into_inner());
            cache.insert(key, &verdict, policy_triggered.clone());
        }
        let record = EvaluationRecord {
            url: req.url.clone(),
            domain: key.domain.clone(),
            verdict,
            policy_triggered,
            shadow_mode: false,
            nsfw_overridable: false,
            latency_ms: elapsed_ms(started),
            cached: false,
        };
        self.append_record(&record, req.is_test);
        (record, cacheable)
    }

    /// A verdict reused from the cache or from an identical page judged at the same time.
    fn reused(url: &str, domain: &str, verdict: &str, policy_triggered: Option<String>, started: Instant) -> EvaluationRecord {
        EvaluationRecord {
            url: url.to_string(),
            domain: domain.to_string(),
            verdict: verdict.to_string(),
            policy_triggered,
            shadow_mode: false,
            nsfw_overridable: false,
            latency_ms: elapsed_ms(started),
            cached: true,
        }
    }

    /// Evaluate a page: page facts in Rust, then the section entries (a BLOCK there skips GLiDE),
    /// then the content-aware cache (its key holds the site route), then in-flight dedupe,
    /// then the glide website verdict and every active custom rule in one batch.
    /// `force_evaluate` skips the cache lookup and the dedupe but still stores its verdict.
    pub async fn evaluate_page(&self, req: EvaluateRequest) -> EvaluationRecord {
        let started = Instant::now();
        if !req.is_test {
            self.active_site.record(&req.url);
        }
        let domain = url::Url::parse(&req.url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_else(|| "example.com".to_string());
        let facts = page_facts_for(&req.url, &req.html, &req.text);
        let word_count = facts.split_whitespace().count();
        let ocr = self.maybe_ocr(req.image_b64.as_deref(), word_count);
        let combined = if ocr.is_empty() { facts } else { format!("{facts}\n{ocr}") };
        let glide_input = glide_input_for(&req.title, &domain, &combined, word_count);
        let active = self.rules_file.active(Utc::now());
        if let Some(section) = blocking_section(&active.sections, &req.url) {
            let record = section_record(&req.url, &domain, section, elapsed_ms(started));
            self.append_record(&record, req.is_test);
            return record;
        }
        let merged = merge_rules(&req.custom_rules, req.custom_rule_threshold, &active.rules);
        let rules = ActiveRules { rules: merged, packs: active.packs, lifted: active.lifted, sections: active.sections };
        let hash = rules_hash(&self.workers.cfg, &req.custom_rules, req.custom_rule_threshold, &rules.rules, &rules.packs);
        let rules_key = with_route(with_passes(hash, &rules.lifted), &req.url);
        let key = PageKey::new(&domain, &req.title, &glide_input, rules_key);

        while !req.force_evaluate {
            let hit = self.cache.lock().unwrap_or_else(|p| p.into_inner()).lookup(&key);
            if let Some((CachedVerdict { block, policy_triggered }, _)) = hit {
                let verdict = if block { "BLOCK" } else { "ALLOW" };
                return Self::reused(&req.url, &domain, verdict, policy_triggered, started);
            }
            match self.in_flight.join(key.flight_key()) {
                Flight::Lead(lead) => {
                    let (record, cacheable) = self.run_page(&req, &key, &glide_input, &rules, started);
                    if cacheable {
                        lead.finish(record.clone());
                    }
                    return record;
                }
                Flight::Wait(rx) => match wait_for(rx, WAIT_LIMIT).await {
                    Waited::Done(shared) => {
                        return Self::reused(&req.url, &domain, &shared.verdict, shared.policy_triggered, started);
                    }
                    Waited::Released => continue,
                    Waited::TimedOut => break,
                },
            }
        }
        self.run_page(&req, &key, &glide_input, &rules, started).0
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
