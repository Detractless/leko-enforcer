//! Contract site-limit-sharing, AC-001 to AC-003 and AC-006: a website time limit is shared or
//! separate, old rules and old usage files keep working, and the save stays write-then-rename.

use chrono_tz::UTC;
use leko_core::domain::PassState;
use leko_core::models::{Pass, Penalty, Period, Schedule, Seal, Sharing, Target, UsageLimit};
use leko_core::services::limit_sharing::{advance_separate, counter_key, is_separate, site_key, spent_sites};
use leko_core::services::usage_days::write_atomic_with;
use leko_core::services::{advance_rule_usage, domain_usage, load_usage_state, save_usage_state, UsageStateFile};
use leko_core::{Moment, TechnologyManagementRule};

const SITES: [&str; 3] = ["chatgpt.com", "gemini.google.com", "claude.ai"];

fn rule(sharing: Sharing) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: "rule-1".to_string(),
        name: "AI sites".to_string(),
        enabled: true,
        target: Target::SpecificWebsites { sites: SITES.iter().map(|s| s.to_string()).collect() },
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

fn moment(second: i64) -> Moment {
    let start = Moment::parse("2026-03-10T10:00:00Z", UTC).unwrap();
    Moment { utc: start.utc + chrono::Duration::seconds(second), zone: UTC }
}

fn no_pass() -> PassState {
    PassState { earned_at: None, used_in_window: 0, window_key: String::new() }
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("leko-limit-sharing-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Seconds on a counter after `ticks` one-minute ticks of looking at `host` under a separate rule.
fn browse_separate(state: &mut UsageStateFile, r: &TechnologyManagementRule, host: &str, from: i64, ticks: i64) {
    for i in 0..=ticks {
        advance_separate(state, r, &moment(from + i * 60), Some(host), false, 10, 120);
    }
}

/// AC-001: "A time-limit rule has a sharing setting, "shared" or "separate"; a rule saved before this change loads as "shared" and works exactly as it does today."
#[test]
fn old_rules_load_as_shared() {
    // A rule saved before this change: its time limit has no sharing field at all.
    let old = serde_json::to_value(rule(Sharing::Shared)).unwrap();
    assert!(old["schedule"]["usage_based"].get("sharing").is_none(), "a shared rule is written the old way");
    let loaded: TechnologyManagementRule = serde_json::from_value(old).unwrap();
    match loaded.schedule.usage_based {
        Some(UsageLimit::TimeLimit { sharing, minutes, .. }) => {
            assert_eq!(sharing, Sharing::Shared, "an old rule loads as shared");
            assert_eq!(minutes, 5);
        }
        other => panic!("expected a time limit, got {other:?}"),
    }
    assert!(!is_separate(&loaded));
    // The setting round-trips when it is "separate".
    let text = serde_json::to_string(&rule(Sharing::Separate)).unwrap();
    assert!(text.contains(r#""sharing":"separate""#), "{text}");
    let back: TechnologyManagementRule = serde_json::from_str(&text).unwrap();
    assert!(is_separate(&back));
    println!("old_rules_load_as_shared: ok");
}

/// AC-002: "With "separate", each site has its own full limit: 5 minutes on chatgpt.com leaves gemini.google.com with all 5 of its minutes."
#[test]
fn separate_limits_count_each_site_alone() {
    let r = rule(Sharing::Separate);
    let mut state = UsageStateFile::default();
    browse_separate(&mut state, &r, "chatgpt.com", 0, 6);
    let (chatgpt, chatgpt_seconds, _) = domain_usage(&state, &site_key(&r.id, "chatgpt.com"));
    let (_, gemini_seconds, _) = domain_usage(&state, &site_key(&r.id, "gemini.google.com"));
    let (_, shared_seconds, _) = domain_usage(&state, &r.id);
    assert_eq!(chatgpt_seconds, 360, "chatgpt.com used its own time");
    assert_eq!(chatgpt.used_minutes, 6);
    assert_eq!(gemini_seconds, 0, "gemini.google.com still has all 5 minutes");
    assert_eq!(shared_seconds, 0, "nothing goes to the rule's single counter");
    assert_eq!(counter_key(&r, Some("www.chatgpt.com")), "rule-1::chatgpt.com");
    let spent = spent_sites(&r, &state, &no_pass(), &moment(400));
    assert_eq!(spent, vec!["chatgpt.com".to_string()], "only the used-up site is spent");
    // Now gemini uses 2 minutes: it has its own count and is still open.
    browse_separate(&mut state, &r, "gemini.google.com", 500, 2);
    let (_, gemini_seconds, _) = domain_usage(&state, &site_key(&r.id, "gemini.google.com"));
    assert_eq!(gemini_seconds, 120);
    assert_eq!(spent_sites(&r, &state, &no_pass(), &moment(700)), vec!["chatgpt.com".to_string()]);
    println!("separate_limits_count_each_site_alone: ok");
}

/// AC-003: "With "shared", every site of the rule still draws from one counter."
#[test]
fn shared_limit_counts_all_sites_together() {
    let r = rule(Sharing::Shared);
    assert!(!is_separate(&r));
    let mut state = UsageStateFile::default();
    // Two minutes on one site, then two minutes on another: one counter adds them up.
    for i in 0..=2 {
        advance_rule_usage(&mut state, &r, &moment(i * 60), true, false, false, 10, 120);
    }
    for i in 3..=5 {
        advance_rule_usage(&mut state, &r, &moment(i * 60), true, false, false, 10, 120);
    }
    let (_, seconds, _) = domain_usage(&state, &r.id);
    assert_eq!(seconds, 300, "all sites draw from the rule's one counter");
    assert_eq!(state.rules.len(), 1, "no per-site counters exist for a shared rule");
    assert_eq!(counter_key(&r, Some("claude.ai")), r.id);
    println!("shared_limit_counts_all_sites_together: ok");
}

/// AC-006: "The usage file written before this change still loads with today's counts, and per-site counts are saved with the same write-then-rename save, so a crash leaves the last good file."
#[test]
fn old_usage_file_still_loads_and_saves_safely() {
    let dir = scratch("usage");
    let path = dir.join("rules.usage-state.json");
    let old = r#"{"version":1,"rules":{"rule-1":{"rule_id":"rule-1","period_key":"2026-03-10","active_seconds":1500,"sessions":2}}}"#;
    std::fs::write(&path, old).unwrap();
    let mut state = load_usage_state(&path).unwrap();
    assert_eq!(state.version, 1, "same version");
    assert_eq!(domain_usage(&state, "rule-1").1, 1500, "today's counts survive");
    // Per-site counts go in the same file, same version, through the same save.
    let r = rule(Sharing::Separate);
    browse_separate(&mut state, &r, "claude.ai", 0, 2);
    save_usage_state(&path, &state).unwrap();
    let again = load_usage_state(&path).unwrap();
    assert_eq!(again.version, 1);
    assert_eq!(domain_usage(&again, "rule-1").1, 1500, "the old counter is untouched");
    assert_eq!(domain_usage(&again, &site_key("rule-1", "claude.ai")).1, 120);
    // A crash half-way through the write leaves the last good file and no temp file.
    let good = std::fs::read(&path).unwrap();
    let crash = write_atomic_with(&path, |file| {
        use std::io::Write;
        file.write_all(b"{\"version\":1,\"rul")?;
        Err(std::io::Error::other("crash"))
    });
    assert!(crash.is_err());
    assert_eq!(std::fs::read(&path).unwrap(), good, "the last good file is still there");
    assert!(!path.with_extension("tmp").exists(), "no half-written temp file is left");
    let _ = std::fs::remove_dir_all(&dir);
    println!("old_usage_file_still_loads_and_saves_safely: ok");
}
