//! Contract site-limit-sharing, AC-004 and AC-005: with a separate limit only the spent site is
//! blocked, and each site's countdown shows that site's own time left.

use std::path::Path;

use chrono::{TimeZone, Utc};
use leko_core::clock::Moment;
use leko_core::models::{Pass, Penalty, Period, Schedule, Seal, Sharing, Target, UsageLimit};
use leko_core::services::limit_sharing::site_key;
use leko_core::services::{save_usage_state, usage_state_path, RuleUsage, UsageStateFile};
use leko_core::store::{save, NativeStore};
use leko_core::TechnologyManagementRule;
use leko_daemon::policy::build_v2_policy_in;
use leko_daemon::site_routes::usage_site::countdown::time_left::time_left_json_at;

const SITES: [&str; 3] = ["chatgpt.com", "gemini.google.com", "claude.ai"];

fn rule(id: &str, sites: &[&str], sharing: Sharing) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: id.to_string(),
        name: format!("Rule {id}"),
        enabled: true,
        target: Target::SpecificWebsites { sites: sites.iter().map(|s| s.to_string()).collect() },
        schedule: Schedule {
            usage_based: Some(UsageLimit::TimeLimit { minutes: 5, period: Period::Daily, sharing }),
            ..Schedule::default()
        },
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::default(),
        seal: Seal::default(),
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
    }
}

/// Write the rules and a usage file where each `(counter key, seconds)` is spent today.
fn write(dir: &Path, rules: Vec<TechnologyManagementRule>, spent: &[(String, u64)]) -> std::path::PathBuf {
    let path = dir.join("rules.json");
    save(&path, &NativeStore { version: 1, rules }).unwrap();
    let mut usage = UsageStateFile::default();
    for (key, seconds) in spent {
        usage.rules.insert(
            key.clone(),
            RuleUsage { rule_id: key.clone(), period_key: "2026-03-10".into(), active_seconds: *seconds, ..RuleUsage::default() },
        );
    }
    save_usage_state(&usage_state_path(&path), &usage).unwrap();
    path
}

fn noon() -> Moment {
    Moment { utc: Utc.with_ymd_and_hms(2026, 3, 10, 12, 0, 0).unwrap(), zone: chrono_tz::UTC }
}

fn blocked(path: &Path) -> Vec<String> {
    let mut domains: Vec<String> = build_v2_policy_in(path, &noon()).blocked.into_iter().map(|b| b.domain).collect();
    domains.sort();
    domains
}

/// AC-004: "With "separate", when one site runs out only that site is blocked; the rule's other sites stay open."
#[test]
fn only_the_spent_site_is_blocked() {
    let dir = tempfile::tempdir().unwrap();
    let spent = [(site_key("r1", "chatgpt.com"), 301)];
    let path = write(dir.path(), vec![rule("r1", &SITES, Sharing::Separate)], &spent);
    assert_eq!(blocked(&path), vec!["chatgpt.com".to_string()], "only the spent site is blocked");
    // The same counts on a shared rule: its single counter is empty, so nothing is blocked,
    // and when the shared counter runs out every site is blocked, as before.
    let path = write(dir.path(), vec![rule("r1", &SITES, Sharing::Shared)], &spent);
    assert!(blocked(&path).is_empty(), "per-site counts mean nothing to a shared rule");
    let path = write(dir.path(), vec![rule("r1", &SITES, Sharing::Shared)], &[("r1".to_string(), 301)]);
    assert_eq!(blocked(&path).len(), 3, "a spent shared rule still blocks all its sites");
    // The same site in a shared rule and a separate rule: each rule judges it by its own counter.
    let two = vec![rule("r1", &SITES, Sharing::Separate), rule("r2", &["claude.ai", "x.com"], Sharing::Shared)];
    let path = write(dir.path(), two, &[(site_key("r1", "gemini.google.com"), 400), ("r2".to_string(), 301)]);
    assert_eq!(blocked(&path), vec!["claude.ai", "gemini.google.com", "x.com"]);
    println!("only_the_spent_site_is_blocked: ok");
}

/// AC-005: "With "separate", the countdown on each site shows that site's own time left."
#[test]
fn time_left_is_per_site_when_separate() {
    let dir = tempfile::tempdir().unwrap();
    let spent = [(site_key("r1", "chatgpt.com"), 240), (site_key("r1", "gemini.google.com"), 60), ("r1".to_string(), 290)];
    let path = write(dir.path(), vec![rule("r1", &SITES, Sharing::Separate)], &spent);
    let left = |domain: &str| time_left_json_at(&path, domain, &noon());
    assert_eq!(left("chatgpt.com")["seconds_left"], 60, "chatgpt.com has its own 60 s left");
    assert_eq!(left("www.gemini.google.com")["seconds_left"], 240, "gemini has its own 240 s left");
    assert_eq!(left("claude.ai")["seconds_left"], 300, "claude.ai has all 5 minutes");
    assert_eq!(left("claude.ai")["limit_seconds"], 300);
    // The same rule shared answers from the rule's one counter for every site.
    let path = write(dir.path(), vec![rule("r1", &SITES, Sharing::Shared)], &spent);
    assert_eq!(time_left_json_at(&path, "claude.ai", &noon())["seconds_left"], 10, "shared: one count for all");
    println!("time_left_is_per_site_when_separate: ok");
}
