//! Contract page-countdown-circle, AC-001 and AC-002: `GET /api/time-left?domain=...` answers
//! the seconds left today on a time-limited site, in the Mac's local day, from the rule and its
//! usage counter, and says "no limit" for a site without a time limit or with its rule off.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use chrono::{TimeZone, Utc};
use leko_core::clock::Moment;
use leko_core::models::{Pass, Penalty, Period, Schedule, Seal, Target, UsageLimit};
use leko_core::services::{save_usage_state, usage_state_path, RuleUsage, UsageStateFile};
use leko_core::store::{save, NativeStore};
use leko_core::TechnologyManagementRule;
use leko_daemon::evaluate::DaemonService;
use leko_daemon::policy::HandoffDebouncer;
use leko_daemon::server::{build_router, AppState};
use leko_daemon::site_routes::usage_site::countdown::time_left::time_left_json_at;
use leko_daemon::workers::{WorkerConfig, WorkerPool};
use serde_json::Value;

fn rule(id: &str, sites: &[&str], enabled: bool, minutes: Option<u32>) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: id.to_string(),
        name: format!("Rule {id}"),
        enabled,
        target: Target::SpecificWebsites { sites: sites.iter().map(|s| s.to_string()).collect() },
        schedule: Schedule {
            usage_based: minutes.map(|minutes| UsageLimit::TimeLimit { minutes, period: Period::Daily, sharing: Default::default() }),
            ..Schedule::default()
        },
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::default(),
        seal: Seal::default(),
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
    }
}

fn write_rules(dir: &Path, rules: Vec<TechnologyManagementRule>, spent: &[(&str, &str, u64)]) -> std::path::PathBuf {
    let path = dir.join("rules.json");
    save(&path, &NativeStore { version: 1, rules }).unwrap();
    let mut usage = UsageStateFile::default();
    for (rule_id, key, seconds) in spent {
        usage.rules.insert(
            rule_id.to_string(),
            RuleUsage { rule_id: rule_id.to_string(), period_key: key.to_string(), active_seconds: *seconds, ..RuleUsage::default() },
        );
    }
    save_usage_state(&usage_state_path(&path), &usage).unwrap();
    path
}

fn at(zone: &str, y: i32, mo: u32, d: u32, h: u32) -> Moment {
    Moment { utc: Utc.with_ymd_and_hms(y, mo, d, h, 0, 0).unwrap(), zone: zone.parse().unwrap() }
}

async fn serve(settings_path: std::path::PathBuf, dir: &Path) -> String {
    let cfg = WorkerConfig { glide_bin: dir.join("missing-glide"), glide_warm_file: None, idle_timeout: Duration::from_secs(60), ..WorkerConfig::default() };
    let state = Arc::new(AppState {
        port: 0,
        settings_path,
        handoff_path: dir.join("block-handoff.json"),
        handoff: HandoffDebouncer::default(),
        service: DaemonService::new(WorkerPool::new(cfg), dir.join("runtime"), None),
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, build_router(state)).await;
    });
    format!("http://{addr}")
}

async fn ask(base: &str, domain: &str) -> Value {
    reqwest::get(format!("{base}/api/time-left?domain={domain}")).await.unwrap().json().await.unwrap()
}

/// AC-001: "time left counts down from the daily limit for a limited site"
#[tokio::test]
async fn time_left_counts_down_from_the_daily_limit_for_a_limited_site() {
    let dir = tempfile::tempdir().unwrap();
    // 30 minute limit, 10 minutes spent today. Los Angeles is still on 9 March at 03:00 UTC on 10 March.
    let path = write_rules(dir.path(), vec![rule("r1", &["netflix.com"], true, Some(30))], &[("r1", "2026-03-09", 600)]);
    let la = at("America/Los_Angeles", 2026, 3, 10, 3);
    let answer = time_left_json_at(&path, "netflix.com", &la);
    assert_eq!(answer["seconds_left"], 1200, "usage already spent is subtracted");
    assert_eq!(answer["limit_seconds"], 1800);
    // The same instant in UTC is already 10 March: that counter is not today's, so nothing is spent.
    let utc = at("UTC", 2026, 3, 10, 3);
    assert_eq!(time_left_json_at(&path, "netflix.com", &utc)["seconds_left"], 1800, "the local day decides, not a fixed UTC day");
    // A subdomain matches, and a spent counter of today gives 0 (never negative).
    let path = write_rules(dir.path(), vec![rule("r1", &["netflix.com"], true, Some(30))], &[("r1", "2026-03-09", 99_999)]);
    assert_eq!(time_left_json_at(&path, "www.netflix.com", &la)["seconds_left"], 0);
    // Two time limits on the same site: the smaller time left wins.
    let both = vec![rule("r1", &["netflix.com"], true, Some(30)), rule("r2", &["netflix.com"], true, Some(15))];
    let path = write_rules(dir.path(), both, &[("r1", "2026-03-09", 600), ("r2", "2026-03-09", 600)]);
    assert_eq!(time_left_json_at(&path, "netflix.com", &la)["seconds_left"], 300);
    // The route answers the same way over HTTP, in the Mac's own zone and today's counter.
    let today = Moment { utc: Utc::now(), zone: leko_core::io::clock_mark::system_zone() };
    let key = leko_core::domain::period_key(Period::Daily, &today);
    let path = write_rules(dir.path(), vec![rule("r1", &["netflix.com"], true, Some(30))], &[("r1", key.as_str(), 600)]);
    let base = serve(path, dir.path()).await;
    let body = ask(&base, "www.netflix.com").await;
    assert_eq!(body["limit_seconds"], 1800);
    let left = body["seconds_left"].as_u64().expect("seconds_left is a number");
    assert!((1195..=1200).contains(&left), "about 1200 s left, got {left}");
    println!("time left counts down from the daily limit for a limited site: ok");
}

/// AC-002: "a site without a time limit has no time left answer"
#[tokio::test]
async fn a_site_without_a_time_limit_has_no_time_left_answer() {
    let dir = tempfile::tempdir().unwrap();
    let rules = vec![
        rule("off", &["netflix.com"], false, Some(30)),
        rule("plain", &["youtube.com"], true, None),
        rule("other", &["hulu.com"], true, Some(30)),
    ];
    let path = write_rules(dir.path(), rules, &[]);
    let base = serve(path, dir.path()).await;
    for domain in ["netflix.com", "youtube.com", "example.org", ""] {
        let body = ask(&base, domain).await;
        assert!(body["limit"].is_null() && body.get("limit").is_some(), "{domain}: {body}");
        assert!(body.get("seconds_left").is_none(), "{domain} has no time left number: {body}");
    }
    // A missing rules file is the same quiet answer, never an error.
    let missing = serve(dir.path().join("none.json"), dir.path()).await;
    assert!(ask(&missing, "netflix.com").await["limit"].is_null());
    // The one site that has a time limit still gets its number.
    assert_eq!(ask(&base, "hulu.com").await["limit_seconds"], 1800);
    println!("a site without a time limit has no time left answer: ok");
}
