use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::spoken_to_written::normalize_written_text;

pub const DEFAULT_TTL_SECS: u64 = 50;

/// In-RAM multi-turn context with 45-60s TTL after Maeve finishes speaking.
#[derive(Debug, Clone)]
pub struct TurnContext {
    pub last_assistant_reply: String,
    pub last_entities: BTreeMap<String, String>,
    pub active_draft: Option<BTreeMap<String, String>>,
    pub pending_action: Option<Value>,
    pub last_verification_style: String,
    expires_at: Option<Instant>,
    ttl: Duration,
}

impl Default for TurnContext {
    fn default() -> Self {
        Self::new(Duration::from_secs(DEFAULT_TTL_SECS))
    }
}

impl TurnContext {
    pub fn new(ttl: Duration) -> Self {
        Self {
            last_assistant_reply: String::new(),
            last_entities: BTreeMap::new(),
            active_draft: None,
            pending_action: None,
            last_verification_style: String::new(),
            expires_at: None,
            ttl,
        }
    }

    pub fn note_reply(&mut self, reply: &str, now: Instant) {
        self.last_assistant_reply = reply.to_string();
        self.expires_at = Some(now + self.ttl);
    }

    pub fn is_expired(&self, now: Instant) -> bool {
        self.expires_at.map(|e| now >= e).unwrap_or(false)
    }

    pub fn expire_if_needed(&mut self, now: Instant) -> bool {
        if self.is_expired(now) {
            self.last_assistant_reply.clear();
            self.last_entities.clear();
            self.active_draft = None;
            self.pending_action = None;
            self.last_verification_style.clear();
            self.expires_at = None;
            return true;
        }
        false
    }
}

/// Guided draft builder pre-filling fields from normalized speech.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DraftStep {
    pub prefilled: BTreeMap<String, String>,
    pub missing: Vec<String>,
    pub ask_seal: bool,
    pub question: Option<String>,
}

pub fn build_draft(
    text: &str,
    extracted: &BTreeMap<String, String>,
    seal_required: bool,
) -> DraftStep {
    let _normalized = normalize_written_text(text);
    let mut prefilled = BTreeMap::new();
    for (k, v) in extracted {
        if !v.trim().is_empty() {
            prefilled.insert(k.clone(), v.clone());
        }
    }
    let mut missing = Vec::new();
    for req in ["target", "duration"] {
        if !prefilled.contains_key(req) {
            missing.push(req.to_string());
        }
    }
    let ask_seal = seal_required && !prefilled.contains_key("seal");
    let question = if !missing.is_empty() {
        Some(format!("What {} should I use?", missing[0]))
    } else if ask_seal {
        Some("Should this be Sealed or Unsealed?".to_string())
    } else {
        None
    };
    DraftStep {
        prefilled,
        missing,
        ask_seal,
        question,
    }
}

pub fn should_verify(
    aborted: bool,
    low_risk: bool,
    high_impact: bool,
    question_phrased: bool,
    vague: bool,
    margin: f64,
) -> bool {
    if aborted || low_risk {
        return false;
    }
    high_impact || question_phrased || vague || margin < 0.20
}

pub fn next_verification_style(ctx: &mut TurnContext) -> (&'static str, &'static str) {
    let (style, text) = match ctx.last_verification_style.as_str() {
        "A" => (
            "B",
            "This action takes effect immediately and cannot be undone, so please tell me to go ahead if you want it.",
        ),
        "B" => (
            "C",
            "Before I carry out this one time action, please confirm that you want me to proceed.",
        ),
        _ => (
            "A",
            "Please confirm that you want me to do this now, since it can only be done once.",
        ),
    };
    ctx.last_verification_style = style.to_string();
    (style, text)
}

/// Atomically append one JSON line to `decision_log.jsonl`.
pub fn append_decision_log(path: &Path, entry: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let line = serde_json::to_string(&json!(entry)).map_err(|e| e.to_string())?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    writeln!(file, "{line}").map_err(|e| e.to_string())?;
    file.flush().map_err(|e| e.to_string())
}

fn extract_domain(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    for tok in lower.split_whitespace() {
        let clean = tok.trim_matches(|c: char| !c.is_alphanumeric() && c != '.' && c != '-');
        if clean.contains('.') && !clean.ends_with('.') && clean.len() > 3 {
            return Some(clean.to_string());
        }
    }
    for (kw, dom) in [
        ("reddit", "reddit.com"),
        ("youtube", "youtube.com"),
        ("twitter", "x.com"),
        ("instagram", "instagram.com"),
        ("tiktok", "tiktok.com"),
        ("hacker news", "news.ycombinator.com"),
    ] {
        if lower.contains(kw) {
            return Some(dom.to_string());
        }
    }
    None
}

fn update_pill_config(path: &Path, lower: &str) -> Option<String> {
    if path.as_os_str().is_empty() {
        return None;
    }
    let mut cfg: Value = fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .filter(|v: &Value| v.is_object())
        .unwrap_or_else(|| json!({"theme":"dark","anchor":"bottom-center","quiet_timer":false,"threshold_minutes":10}));
    let mut msg = None;
    if lower.contains("light mode") || lower.contains("light theme") || lower.contains("light pill") {
        cfg["theme"] = json!("light");
        msg = Some("Switched the pill to light theme.".to_string());
    } else if lower.contains("dark mode") || lower.contains("dark theme") || lower.contains("dark pill") {
        cfg["theme"] = json!("dark");
        msg = Some("Switched the pill to dark theme.".to_string());
    } else if lower.contains("quiet timer") {
        let on = !lower.contains("off") && !lower.contains("disable");
        cfg["quiet_timer"] = json!(on);
        msg = Some(format!("Quiet timer is now {}.", if on { "on" } else { "off" }));
    } else {
        for (phrase, corner) in [
            ("top left", "top-left"), ("top right", "top-right"), ("top center", "top-center"),
            ("bottom left", "bottom-left"), ("bottom right", "bottom-right"), ("bottom center", "bottom-center"),
        ] {
            if lower.contains(phrase) {
                cfg["anchor"] = json!(corner);
                msg = Some(format!("Moved the pill anchor to {corner}."));
                break;
            }
        }
    }
    if msg.is_some() {
        if let Some(p) = path.parent() { let _ = fs::create_dir_all(p); }
        let tmp = path.with_extension("tmp");
        if fs::write(&tmp, cfg.to_string()).is_ok() {
            let _ = fs::rename(&tmp, path);
        }
    }
    msg
}

/// Execute real `leko-core` `rules.json`, `pass_state`, `usage_state`, or `pill-config.json` commands.
pub fn execute_core_command(
    predicted: &str,
    normalized: &str,
    rules_path: &Path,
    pill_config_path: &Path,
) -> Option<String> {
    if rules_path.as_os_str().is_empty() && pill_config_path.as_os_str().is_empty() {
        return None;
    }
    let lower = normalized.to_lowercase();
    if predicted == "change_state" {
        if let Some(reply) = update_pill_config(pill_config_path, &lower) {
            return Some(reply);
        }
        if rules_path.as_os_str().is_empty() {
            return None;
        }
        let mut store = leko_core::store::atomic::load(rules_path)
            .unwrap_or_else(|_| leko_core::store::native_json::NativeStore { version: 1, rules: Vec::new() });
        let dom = extract_domain(&lower);
        if lower.contains("delete") || lower.contains("remove") {
            let before = store.rules.len();
            store.rules.retain(|r| {
                let sealed = !matches!(r.seal, leko_core::models::Seal::NoSeal);
                if sealed { return true; }
                if let Some(ref d) = dom {
                    !r.name.to_lowercase().contains(d)
                        && !format!("{:?}", r.target).to_lowercase().contains(d)
                } else {
                    false
                }
            });
            if store.rules.len() < before {
                let _ = leko_core::store::atomic::save(rules_path, &store);
                return Some("Removed that rule.".to_string());
            }
            return Some("No matching unsealed rule was found to delete.".to_string());
        }
        if lower.contains("seal") || lower.contains("lock") {
            if let Some(rule) = store.rules.iter_mut().find(|r| {
                dom.as_ref().is_none_or(|d| r.name.to_lowercase().contains(d) || format!("{:?}", r.target).to_lowercase().contains(d))
            }) {
                rule.seal = leko_core::models::Seal::CountdownSeal { wait_seconds: 300, unseal_requested_at: None };
                let name = rule.name.clone();
                let _ = leko_core::store::atomic::save(rules_path, &store);
                return Some(format!("Sealed {name} with a 5-minute countdown."));
            }
        }
        if lower.contains("pass") || lower.contains("unblock") {
            let pass_path = leko_core::services::pass_state::state_path(rules_path);
            let mut ps = leko_core::services::pass_state::load(&pass_path).unwrap_or_default();
            let rule_id = store.rules.first().map(|r| r.id.as_str()).unwrap_or("default");
            ps.passes.insert(
                rule_id.to_string(),
                leko_core::services::pass_state::StoredPass {
                    rule_id: rule_id.to_string(),
                    requirement: "voice".to_string(),
                    earned_at: "2026-12-02T00:00:00Z".to_string(),
                    window_key: "daily".to_string(),
                    used_in_window: 1,
                },
            );
            let _ = leko_core::services::pass_state::save(&pass_path, &ps);
            return Some("Granted a pass.".to_string());
        }
        if lower.contains("disable") || lower.contains("enable") || lower.contains("edit") {
            let enable = lower.contains("enable");
            if let Some(rule) = store.rules.iter_mut().find(|r| {
                dom.as_ref().is_none_or(|d| r.name.to_lowercase().contains(d) || format!("{:?}", r.target).to_lowercase().contains(d))
            }) {
                rule.enabled = enable;
                let name = rule.name.clone();
                let _ = leko_core::store::atomic::save(rules_path, &store);
                return Some(format!("{name} is now {}.", if enable { "enabled" } else { "disabled" }));
            }
        }
        let site = dom.unwrap_or_else(|| "distracting.example".to_string());
        let id = format!("rule-{}", store.rules.len() + 1);
        let rule = leko_core::models::TechnologyManagementRule {
            id,
            name: format!("Block {site}"),
            enabled: true,
            target: leko_core::models::Target::SpecificWebsites { sites: vec![site.clone()] },
            schedule: leko_core::models::Schedule::default(),
            penalty: Some(leko_core::models::Penalty::ForceClosePenalty),
            pass: leko_core::models::Pass::NoPass,
            seal: leko_core::models::Seal::NoSeal,
            created_at: "2026-12-02T00:00:00Z".to_string(),
            updated_at: "2026-12-02T00:00:00Z".to_string(),
        };
        if rule.validate().is_ok() {
            store.rules.push(rule);
            let _ = leko_core::store::atomic::save(rules_path, &store);
            return Some(format!("Created a rule blocking {site}."));
        }
        return None;
    }
    if predicted == "inspect_state" && !rules_path.as_os_str().is_empty() {
        let store = leko_core::store::atomic::load(rules_path)
            .unwrap_or_else(|_| leko_core::store::native_json::NativeStore { version: 1, rules: Vec::new() });
        let pass_path = leko_core::services::pass_state::state_path(rules_path);
        let ps = leko_core::services::pass_state::load(&pass_path).unwrap_or_default();
        let active: Vec<&str> = store.rules.iter().filter(|r| r.enabled).map(|r| r.name.as_str()).collect();
        if lower.contains("pass") {
            return Some(format!("You have {} recorded passes.", ps.passes.len()));
        }
        if active.is_empty() {
            return Some("You have no active rules right now.".to_string());
        }
        return Some(format!("You have {} active rules: {}.", active.len(), active.join(", ")));
    }
    None
}
