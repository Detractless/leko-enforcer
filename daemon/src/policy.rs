use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use leko_core::clock::Moment;
use leko_core::domain::decision::decide_tracked;
use leko_core::domain::PassState;
use leko_core::io::clock_mark::system_zone;
use leko_core::services::{
    domain_state, domain_usage, load_pass_state, load_usage_state, pass_state_path, usage_state_path,
};
use leko_core::models::Target;
use leko_core::services::limit_sharing::{is_separate, spent_sites};
use leko_core::TechnologyManagementRule;
use serde::{Deserialize, Serialize};

use crate::site_routes::section_match::is_section_entry;
use serde_json::{json, Value};

pub use crate::rule_speech::{display_site, format_block_speech};

/// One enforced site as the extension reads it: `domain` plus the rule that blocks it. The old
/// keys (`rule_title`, `mechanic`) are written next to the new ones (`rule_name`, `rule_kind`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EnforcedSite {
    pub domain: String,
    pub rule_id: String,
    pub rule_title: String,
    pub mechanic: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct V2Policy {
    pub version: String,
    pub allow_only: Option<Value>,
    pub blocked: Vec<EnforcedSite>,
    pub allowed: Vec<String>,
}

/// Adds `rule_name` and `rule_kind` beside the old `rule_title` and `mechanic`, same values.
fn with_new_rule_keys(mut value: Value) -> Value {
    if let Some(object) = value.as_object_mut() {
        for (old, new) in [("rule_title", "rule_name"), ("mechanic", "rule_kind")] {
            if let Some(found) = object.get(old).cloned() {
                object.insert(new.to_string(), found);
            }
        }
    }
    value
}

impl V2Policy {
    /// What the extension reads: every old key as before, plus the new keys with the same values.
    pub fn to_json(&self) -> Value {
        let enforced: Vec<Value> = self
            .blocked
            .iter()
            .map(|site| with_new_rule_keys(serde_json::to_value(site).unwrap_or(Value::Null)))
            .collect();
        let allow_only = self.allow_only.clone().map(with_new_rule_keys);
        json!({
            "version": self.version,
            "allow_only": allow_only,
            "blocked": enforced,
            "allowed": self.allowed,
            "allow_only_websites": allow_only,
            "enforced_sites": enforced,
            "allowed_sites": self.allowed,
        })
    }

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
pub(crate) fn readable_rules(path: &Path) -> Vec<TechnologyManagementRule> {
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
/// It runs in the Mac's own zone, so a daily limit turns over at the user's midnight.
pub fn build_v2_policy(settings_path: &Path) -> V2Policy {
    let moment = Moment { utc: chrono::Utc::now(), zone: system_zone() };
    build_v2_policy_in(settings_path, &moment)
}

/// The policy at `now`, read in UTC.
pub fn build_v2_policy_at(settings_path: &Path, now: chrono::DateTime<chrono::Utc>) -> V2Policy {
    build_v2_policy_in(settings_path, &Moment { utc: now, zone: chrono_tz::UTC })
}

/// The policy at `moment`. Usage comes from the usage state file next to the rules file, so a
/// rule whose time or session limit is used up blocks its sites. A rule whose earned pass (from
/// the pass state file next to the rules file) is active right now is lifted. An unreadable
/// state file counts as nothing used and no pass.
pub fn build_v2_policy_in(settings_path: &Path, moment: &Moment) -> V2Policy {
    let rules = readable_rules(settings_path);
    let passes = load_pass_state(&pass_state_path(settings_path)).unwrap_or_default();
    let usage_file = load_usage_state(&usage_state_path(settings_path)).unwrap_or_default();
    let mut blocked: Vec<EnforcedSite> = Vec::new();
    let mut allowed = Vec::new();
    let mut allow_only = None;
    let mut lifted = 0;
    for rule in &rules {
        let pass = domain_state(&passes, &rule.id);
        if is_separate(rule) {
            // Each site has its own counter: only the sites that used theirs up are blocked.
            for site in spent_sites(rule, &usage_file, &pass, moment) {
                let domain = display_site(&site);
                if !blocked.iter().any(|b| b.domain == domain) {
                    blocked.push(EnforcedSite {
                        domain,
                        rule_id: rule.id.clone(),
                        rule_title: rule.name.clone(),
                        mechanic: "schedule".to_string(),
                    });
                }
            }
            continue;
        }
        let (usage, _, session_open) = domain_usage(&usage_file, &rule.id);
        if !decide_tracked(rule, moment, &usage, session_open, &pass).enforced {
            let no_pass = PassState { earned_at: None, used_in_window: 0, window_key: String::new() };
            lifted += usize::from(pass.earned_at.is_some() && decide_tracked(rule, moment, &usage, session_open, &no_pass).enforced);
            continue;
        }
        match &rule.target {
            Target::SpecificWebsites { sites } => {
                // Section entries (a path) are judged per page in /api/evaluate, never as a whole domain.
                for domain in sites.iter().filter(|site| !is_section_entry(site)).map(|site| display_site(site)) {
                    if !blocked.iter().any(|b| b.domain == domain) {
                        blocked.push(EnforcedSite {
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
