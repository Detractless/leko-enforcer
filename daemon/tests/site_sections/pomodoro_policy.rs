//! AC-010: `/api/policy` and the `/api/evaluate` cache key follow Pomodoro work and break.

use leko_core::models::{Schedule, Target, TimeBasedSchedule};
use leko_core::services::{pass_state_path, record_pass, save_pass_state, PassStateFile};
use leko_daemon::custom_rules::rules_file::RulesFile;
use leko_daemon::custom_rules::{rules_hash, with_passes};
use leko_daemon::policy::build_v2_policy_at;
use leko_daemon::site_routes::with_route;
use leko_daemon::workers::WorkerConfig;

use crate::{at, site_rule, AT};

fn pomodoro() -> Schedule {
    let time_based = TimeBasedSchedule::PomodoroSchedule { work_minutes: 25, break_minutes: 5, cycles: 2, started_at: Some(AT.into()) };
    Schedule { time_based, ..Schedule::default() }
}

pub fn check() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("rules.json");
    let mut sites = site_rule("sites", Target::SpecificWebsites { sites: vec!["news.example".into()] });
    sites.schedule = pomodoro();
    let custom = Target::CustomWebsiteRule { text: "No gossip".into(), yes_description: None, no_description: None };
    let mut words = site_rule("words", custom);
    words.schedule = pomodoro();
    let rules = vec![sites, words];
    leko_core::store::save(&path, &leko_core::store::NativeStore { version: 1, rules: rules.clone() }).unwrap();

    let domains = |now: &str| build_v2_policy_at(&path, at(now)).blocked.into_iter().map(|site| site.domain).collect::<Vec<_>>();
    assert!(domains("2025-12-31T23:59:00Z").is_empty(), "idle before the start");
    assert_eq!(domains("2026-01-01T00:10:00Z"), ["news.example"], "work 1 blocks");
    assert!(domains("2026-01-01T00:25:00Z").is_empty(), "the minute work ends is a break");
    assert!(domains("2026-01-01T00:29:59Z").is_empty(), "break 1");
    assert_eq!(domains("2026-01-01T00:30:00Z"), ["news.example"], "work 2 blocks");
    assert!(domains("2026-01-01T00:55:00Z").is_empty(), "finished when the last work block ends");

    let file = RulesFile::new(Some(path.clone()), chrono_tz::UTC);
    let url = "https://news.example/today";
    let key = |now: &str| {
        let active = file.active(at(now));
        let hash = rules_hash(&WorkerConfig::default(), &[], None, &active.rules, &active.packs);
        (active.rules.len(), active.lifted.len(), with_route(with_passes(hash, &active.lifted), url))
    };
    let (work_rules, _, work_key) = key("2026-01-01T00:10:00Z");
    let (break_rules, _, break_key) = key("2026-01-01T00:27:00Z");
    assert_eq!((work_rules, break_rules), (1, 0), "the custom rule is scored only during work");
    assert_ne!(work_key, break_key, "an ALLOW cached during a break is not reused once work starts");
    assert_eq!(key("2026-01-01T00:40:00Z").2, work_key, "work keys match each other");

    // An earned pass still lifts both rules during work.
    let earned = at("2026-01-01T00:05:00Z");
    let mut state = PassStateFile::default();
    for rule in &rules {
        let moment = leko_core::clock::Moment { utc: earned, zone: chrono_tz::UTC };
        record_pass(&mut state, rule, &moment, "2026-01-01".into()).unwrap();
    }
    save_pass_state(&pass_state_path(&path), &state).unwrap();
    assert!(domains("2026-01-01T00:10:00Z").is_empty(), "the pass lifts the sites during work");
    let (lifted_rules, lifted, lifted_key) = key("2026-01-01T00:10:00Z");
    assert_eq!((lifted_rules, lifted), (0, 2));
    assert_ne!(lifted_key, work_key);
    assert_eq!(domains("2026-01-01T00:40:00Z"), ["news.example"], "work blocks again once the pass ends");
}
