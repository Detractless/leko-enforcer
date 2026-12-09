use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use leko_core::clock::Moment;
use leko_core::domain::decision::decide_tracked;
use leko_core::domain::{PassState, UsageState};
use leko_core::services::{domain_state, load_pass_state, pass_state_path};
use leko_core::models::{policy_pack, PackKind, Target};
use leko_core::TechnologyManagementRule;
use serde::{Deserialize, Serialize};

use crate::site_routes::section_match::is_section_entry;
use serde_json::{json, Value};

const SAFETY_REASONS: &[&str] = &[
    "nsfw",
    "nsfw_visual",
    "nsfw_chunk_density",
    "nsfw_domain_purpose",
    "erotic_suggestive",
    "adult_content",
];

/// The plain spoken name for a block category. The 9 block packs use core's catalog name, so
/// the spoken reason and the pack list never drift apart.
fn category_phrase(key: &str) -> Option<&'static str> {
    match key {
        "nsfw" => Some("adult content"),
        "streaming" => Some("video streaming"),
        "news" => Some("news"),
        _ => policy_pack(key).filter(|pack| pack.kind == PackKind::Block).map(|pack| pack.spoken),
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

/// One blocked site as the extension reads it: `domain` plus the rule that blocks it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BlockedSite {
    pub domain: String,
    pub rule_id: String,
    pub rule_title: String,
    pub mechanic: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct V2Policy {
    pub version: String,
    pub allow_only: Option<Value>,
    pub blocked: Vec<BlockedSite>,
    pub allowed: Vec<String>,
}

impl V2Policy {
    /// The rule that blocks this domain (or a parent of it), as the handoff speech reads it.
    pub fn blocked_meta(&self, domain: &str) -> Option<Value> {
        let site = display_site(domain);
        let hit = self.blocked.iter().find(|b| site == b.domain || site.ends_with(&format!(".{}", b.domain)))?;
        Some(json!({ "rule_id": hit.rule_id, "rule_title": hit.rule_title, "mechanic": hit.mechanic }))
    }
}

/// The rules file the policy reads: `LEKO_SETTINGS_PATH`, else the daemon's rules file
/// (`LEKO_RULES_PATH`, else core's default).
pub fn default_settings_path() -> PathBuf {
    for var in ["LEKO_SETTINGS_PATH", "LEKO_RULES_PATH"] {
        if let Ok(p) = std::env::var(var) {
            if !p.trim().is_empty() {
                return PathBuf::from(p);
            }
        }
    }
    leko_core::store::rules_path_in(&leko_core::store::default_pill_config_dir())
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

/// The rules in a rules file, one by one: a rule of a kind this build does not know, or a broken
/// one, is skipped instead of failing the whole file. A missing or unreadable file has none.
fn readable_rules(path: &Path) -> Vec<TechnologyManagementRule> {
    let Ok(bytes) = fs::read(path) else { return Vec::new() };
    let Ok(file) = serde_json::from_slice::<Value>(&bytes) else { return Vec::new() };
    let rows = file.get("rules").and_then(Value::as_array).cloned().unwrap_or_default();
    rows.into_iter()
        .filter_map(|row| serde_json::from_value::<TechnologyManagementRule>(row).ok())
        .filter(|rule| rule.validate().is_ok())
        .collect()
}

/// Build the extension policy from the rules file: sites of every enforced specific-websites
/// rule are blocked; the first enforced allow-only rule turns allow-only on with its sites.
pub fn build_v2_policy(settings_path: &Path) -> V2Policy {
    build_v2_policy_at(settings_path, chrono::Utc::now())
}

/// The policy at `now`. A rule whose earned pass (from the pass state file next to the rules
/// file) is active right now is lifted; an unreadable pass state lifts nothing.
pub fn build_v2_policy_at(settings_path: &Path, now: chrono::DateTime<chrono::Utc>) -> V2Policy {
    let rules = readable_rules(settings_path);
    let passes = load_pass_state(&pass_state_path(settings_path)).unwrap_or_default();
    let moment = Moment { utc: now, zone: chrono_tz::UTC };
    let empty_usage = UsageState { period_key: String::new(), used_minutes: 0, sessions: 0 };
    let mut blocked: Vec<BlockedSite> = Vec::new();
    let mut allowed = Vec::new();
    let mut allow_only = None;
    let mut lifted = 0;
    for rule in &rules {
        let pass = domain_state(&passes, &rule.id);
        if !decide_tracked(rule, &moment, &empty_usage, false, &pass).enforced {
            let no_pass = PassState { earned_at: None, used_in_window: 0, window_key: String::new() };
            lifted += usize::from(pass.earned_at.is_some() && decide_tracked(rule, &moment, &empty_usage, false, &no_pass).enforced);
            continue;
        }
        match &rule.target {
            Target::SpecificWebsites { sites } => {
                // Section entries (a path) are judged per page in /api/evaluate, never as a whole domain.
                for domain in sites.iter().filter(|site| !is_section_entry(site)).map(|site| display_site(site)) {
                    if !blocked.iter().any(|b| b.domain == domain) {
                        blocked.push(BlockedSite {
                            domain,
                            rule_id: rule.id.clone(),
                            rule_title: rule.name.clone(),
                            mechanic: "schedule".to_string(),
                        });
                    }
                }
            }
            Target::AllowOnlyWebsites { allowed_sites, .. } if allow_only.is_none() => {
                allow_only = Some(json!({ "rule_id": rule.id, "rule_title": rule.name, "mechanic": "allow_only" }));
                allowed.extend(allowed_sites.iter().map(|site| display_site(site)));
            }
            _ => {}
        }
    }
    let version = format!("v2-{}-{}-{}-{}-{}", rules.len(), blocked.len(), allowed.len(), allow_only.is_some(), lifted);
    V2Policy { version, allow_only, blocked, allowed }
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
