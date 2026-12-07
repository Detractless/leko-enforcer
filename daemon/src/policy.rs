use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use leko_core::clock::Moment;
use leko_core::domain::decision::decide_tracked;
use leko_core::domain::{PassState, UsageState};
use leko_core::store::atomic::load as load_native_store;
use leko_core::store::native_json::NativeStore;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const SAFETY_REASONS: &[&str] = &[
    "nsfw",
    "nsfw_visual",
    "nsfw_chunk_density",
    "nsfw_domain_purpose",
    "erotic_suggestive",
    "adult_content",
];

fn category_phrase(key: &str) -> Option<&'static str> {
    match key {
        "nsfw" => Some("adult content"),
        "streaming" => Some("video streaming"),
        "games" => Some("gaming"),
        "gambling" => Some("gambling"),
        "social_media" => Some("social media"),
        "ai_chatbots" => Some("AI chatbots"),
        "manga_comics" => Some("manga and comics"),
        "shopping" => Some("shopping"),
        "news" => Some("news"),
        "music" => Some("music"),
        "food_delivery" => Some("food delivery"),
        _ => None,
    }
}

/// Normalize a URL or domain string to a clean display hostname.
pub fn display_site(domain_or_url: &str) -> String {
    let raw = domain_or_url.trim();
    let host = if raw.contains("://") {
        url::Url::parse(raw)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_else(|| raw.to_string())
    } else {
        raw.split('/').next().unwrap_or(raw).to_string()
    };
    let clean = host
        .trim_start_matches("www.")
        .trim_end_matches('.')
        .to_string();
    if clean.is_empty() {
        "This site".to_string()
    } else {
        clean
    }
}

/// Deterministic spoken block sentence.
pub fn format_block_speech(
    domain_or_url: &str,
    reason: &str,
    rule_meta: Option<&Value>,
    pass_status: Option<&str>,
) -> String {
    let site = display_site(domain_or_url);
    let why = reason.trim();
    let suffix = match pass_status {
        Some("available") => " A Pass is available for this rule.",
        Some("cap_reached") | Some("used_all") => " You've used all the Passes for this rule.",
        _ => "",
    };

    if SAFETY_REASONS.contains(&why) || why.starts_with("hard_safety:nsfw") {
        return "This site is blocked by a safety filter.".to_string();
    }
    if matches!(why, "daemon_unavailable" | "daemon_timeout" | "daemon_error") {
        return format!("{site} is blocked because Leko couldn't check your rules.{suffix}");
    }

    if let Some(meta) = rule_meta {
        let mechanic = meta
            .get("mechanic")
            .and_then(Value::as_str)
            .unwrap_or("");
        let title = meta
            .get("rule_title")
            .or_else(|| meta.get("title"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let phrase = if title.is_empty() {
            "a rule".to_string()
        } else {
            format!("your rule called {title}")
        };
        let end_text = meta
            .get("end_text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let reset_text = meta
            .get("reset_text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        let reset_clause = if reset_text.is_empty() {
            String::new()
        } else {
            format!(" Your limit resets {reset_text}.")
        };

        if mechanic == "time_limit" {
            return if !end_text.is_empty() {
                format!("{site} is blocked until {end_text} because you've reached {phrase}.{suffix}")
            } else {
                format!("{site} is blocked because you've reached {phrase}.{reset_clause}{suffix}")
            };
        }
        if mechanic == "session_limit" {
            return format!(
                "{site} is blocked because you've used all the visits allowed by {phrase}.{reset_clause}{suffix}"
            );
        }
        if mechanic == "allow_only" {
            let tail = if !end_text.is_empty() {
                format!("it's blocked until {end_text} by {phrase}.")
            } else if meta.get("always_on").and_then(Value::as_bool).unwrap_or(false) {
                format!("{phrase} blocks it.")
            } else {
                format!("it's blocked while {phrase} is active.")
            };
            return format!("{site} isn't one of your Allow-Only Websites, so {tail}{suffix}");
        }
        if !mechanic.is_empty() {
            return if !end_text.is_empty() {
                format!("{site} is blocked until {end_text} by {phrase}.{suffix}")
            } else if meta.get("always_on").and_then(Value::as_bool).unwrap_or(false) {
                format!("{site} is blocked by {phrase}.{suffix}")
            } else {
                format!("{site} is blocked while {phrase} is active.{suffix}")
            };
        }
        if !title.is_empty() {
            return format!("{site} is blocked by your rule called {title}.{suffix}");
        }
    }

    if let Some(cat) = category_phrase(why) {
        return format!("{site} is blocked because it's in the {cat} category.{suffix}");
    }
    format!("{site} is blocked.{suffix}")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct V2Policy {
    pub version: String,
    pub allow_only: Option<Value>,
    pub blocked: BTreeMap<String, Value>,
    pub allowed: Vec<String>,
}

pub fn default_settings_path() -> PathBuf {
    if let Ok(p) = std::env::var("LEKO_SETTINGS_PATH") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join("Library/Application Support/Leko/settings.zip")
}

pub fn default_handoff_path() -> PathBuf {
    if let Ok(p) = std::env::var("LEKO_BLOCK_HANDOFF_PATH") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join("Library/Application Support/Leko/block-handoff.json")
}

/// Build v2 extension policy directly from `leko-core` `settings.zip`.
pub fn build_v2_policy(settings_path: &Path) -> V2Policy {
    let store: NativeStore = if settings_path.is_file() {
        load_native_store(settings_path).unwrap_or_else(|_| NativeStore::empty())
    } else {
        NativeStore::empty()
    };
    let moment = Moment {
        utc: chrono::Utc::now(),
        zone: chrono_tz::UTC,
    };
    let mut blocked = BTreeMap::new();
    let mut allowed = Vec::new();
    let mut allow_only = None;

    let empty_usage = UsageState {
        period_key: String::new(),
        used_minutes: 0,
        sessions: 0,
    };
    let empty_pass = PassState {
        earned_at: None,
        used_in_window: 0,
        window_key: String::new(),
    };

    for rule in &store.rules {
        let decision = decide_tracked(rule, &moment, &empty_usage, false, &empty_pass);
        let target_val = serde_json::to_value(&rule.target).unwrap_or(Value::Null);
        if let Some(sites) = target_val.get("websites").and_then(Value::as_array) {
            for site in sites.iter().filter_map(Value::as_str) {
                let d = display_site(site);
                if decision.enforced {
                    blocked.insert(
                        d,
                        json!({
                            "rule_id": rule.id,
                            "rule_title": rule.name,
                            "mechanic": "schedule",
                        }),
                    );
                } else {
                    allowed.push(d);
                }
            }
        }
        if target_val.get("allow_only").and_then(Value::as_bool).unwrap_or(false) && allow_only.is_none() {
            allow_only = Some(json!({
                "rule_id": rule.id,
                "rule_title": rule.name,
                "mechanic": "allow_only",
            }));
        }
    }
    let version = format!("v2-{}-{}", store.rules.len(), blocked.len());
    V2Policy {
        version,
        allow_only,
        blocked,
        allowed,
    }
}

#[derive(Default)]
pub struct HandoffDebouncer {
    last: Mutex<(String, f64)>,
}

impl HandoffDebouncer {
    /// Atomically write `block-handoff.json` with `"version": 1` and 3.0s per-domain debounce.
    pub fn emit(
        &self,
        path: &Path,
        domain: &str,
        reason: &str,
        speech: &str,
    ) -> Option<Value> {
        let site = display_site(domain);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        {
            let mut guard = self.last.lock().unwrap_or_else(|p| p.into_inner());
            if guard.0 == site && (now - guard.1) < 3.0 {
                return None;
            }
            *guard = (site.clone(), now);
        }

        let payload = json!({
            "version": 1,
            "event": "block_handoff",
            "domain": site,
            "reason": reason,
            "speech": speech,
            "at": now,
            "id": format!("{:.3}-{site}", now),
        });
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("json.tmp");
        if let Ok(mut file) = fs::File::create(&tmp) {
            if let Ok(bytes) = serde_json::to_vec(&payload) {
                let _ = file.write_all(&bytes);
                let _ = file.flush();
                let _ = fs::rename(&tmp, path);
                return Some(payload);
            }
        }
        let _ = fs::remove_file(&tmp);
        None
    }
}

/// Evaluate custom website rules via `glide-eval-cli` `custom_rule`; with no caller threshold the glide default applies.
pub fn evaluate_custom_rules(
    workers: &crate::workers::WorkerPool,
    text: &str,
    rules: &[String],
    threshold: Option<f64>,
) -> (String, Option<String>) {
    for rule in rules.iter().map(|r| r.trim()).filter(|r| !r.is_empty()) {
        let mut req = json!({ "mode": "custom_rule", "text": text, "rule": rule });
        if let Some(t) = threshold {
            req["threshold"] = json!(t);
        }
        if let Ok(score) = workers.score_glide(&req) {
            let v = score.verdict.as_deref().unwrap_or("ALLOW");
            if v == "BLOCK" {
                return ("BLOCK".to_string(), Some(format!("custom_rule:{rule}")));
            }
        }
    }
    ("ALLOW".to_string(), None)
}
