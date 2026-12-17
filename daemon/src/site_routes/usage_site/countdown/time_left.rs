//! Seconds left today on a website under a time-limit rule, for `GET /api/time-left`.
//! The rule logic matches the app side (`active_time_limit_remaining` in the cli): a rule that
//! is off, outside its active time or lifted by a pass does not count, and the smallest time
//! left over all matching time-limit rules wins. The period key uses the Mac's own zone.

use std::path::Path;

use leko_core::clock::Moment;
use leko_core::domain::{is_time_active, pass_active, period_key};
use leko_core::io::clock_mark::system_zone;
use leko_core::models::{Target, UsageLimit};
use leko_core::services::limit_sharing::{is_separate, site_key};
use leko_core::services::{domain_state, domain_usage, load_pass_state, load_usage_state, pass_state_path, usage_state_path};
use serde_json::{json, Value};

use crate::policy::readable_rules;
use crate::rule_speech::display_site;
use crate::site_routes::section_match::is_section_entry;

fn host_matches(host: &str, site: &str) -> bool {
    host == site || host.ends_with(&format!(".{site}"))
}

/// `(seconds_left, limit_seconds)` of the tightest time limit on `domain`, or `None`.
pub fn time_left_at(settings_path: &Path, domain: &str, moment: &Moment) -> Option<(u64, u64)> {
    let host = display_site(domain).to_lowercase();
    if host.is_empty() || host == "this site" {
        return None;
    }
    let passes = load_pass_state(&pass_state_path(settings_path)).unwrap_or_default();
    let usage_file = load_usage_state(&usage_state_path(settings_path)).unwrap_or_default();
    let mut best: Option<(u64, u64)> = None;
    for rule in readable_rules(settings_path) {
        let Some(UsageLimit::TimeLimit { minutes, period, .. }) = &rule.schedule.usage_based else { continue };
        let Target::SpecificWebsites { sites } = &rule.target else { continue };
        if !rule.enabled || !is_time_active(&rule.schedule.time_based, moment) {
            continue;
        }
        let covering = sites
            .iter()
            .filter(|site| !is_section_entry(site))
            .filter(|site| host_matches(&host, &display_site(site).to_lowercase()))
            .max_by_key(|site| display_site(site).len());
        let Some(site) = covering else { continue };
        if pass_active(&rule.pass, &domain_state(&passes, &rule.id), moment) {
            continue;
        }
        // A separate rule keeps one counter per site, so the answer is that site's own time left.
        let counter = if is_separate(&rule) { site_key(&rule.id, site) } else { rule.id.clone() };
        let (state, active_seconds, _) = domain_usage(&usage_file, &counter);
        let used = if state.period_key == period_key(*period, moment) { active_seconds } else { 0 };
        let limit = u64::from(*minutes).saturating_mul(60);
        let left = limit.saturating_sub(used);
        if best.map_or(true, |(best_left, _)| left < best_left) {
            best = Some((left, limit));
        }
    }
    best
}

/// The JSON answer at `moment`: seconds left and the limit, or `"limit": null` when none applies.
pub fn time_left_json_at(settings_path: &Path, domain: &str, moment: &Moment) -> Value {
    let domain = display_site(domain).to_lowercase();
    match time_left_at(settings_path, &domain, moment) {
        Some((left, limit)) => json!({ "domain": domain, "seconds_left": left, "limit_seconds": limit }),
        None => json!({ "domain": domain, "limit": null }),
    }
}

/// The JSON answer now, in the Mac's time zone.
pub fn time_left_json(settings_path: &Path, domain: &str) -> Value {
    time_left_json_at(settings_path, domain, &Moment { utc: chrono::Utc::now(), zone: system_zone() })
}
