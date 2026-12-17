use std::fs;

use leko_cli::arguments::parse;
use leko_cli::services::enforcement_loop::enforce_with;
use leko_cli::services::os_executor::{ForegroundActivity, MockExecutor, ObservedApp};
use leko_core::models::{Pass, Penalty, Period, Schedule, Seal, Target, UsageLimit};
use leko_core::store::NativeStore;
use leko_core::TechnologyManagementRule;

fn usage_rule(limit: UsageLimit) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: "r1".to_string(),
        name: "Study".to_string(),
        enabled: true,
        target: Target::SpecificApps { apps: vec!["com.example.Bad".to_string()] },
        schedule: Schedule { usage_based: Some(limit), ..Schedule::default() },
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Pass::NoPass,
        seal: Seal::default(),
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
    }
}

fn run_tick(store: &std::path::Path, usage: &std::path::Path, at: &str, mock: &mut MockExecutor) {
    let argv = [
        "enforce", store.to_str().unwrap(), "--once", "--usage-state",
        usage.to_str().unwrap(), "--at", at,
    ].iter().map(|v| v.to_string()).collect::<Vec<String>>();
    assert!(enforce_with(&parse(&argv).unwrap(), &mut Vec::new(), &mut Vec::new(), mock).is_ok());
}

fn watching() -> Option<ForegroundActivity> {
    Some(ForegroundActivity { bundle_id: Some("com.example.Bad".into()), ..Default::default() })
}

#[test]
fn foreground_observer_is_injected_and_deterministic() {
    let dir = std::env::temp_dir().join(format!("leko-obs-inj-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let store = dir.join("store.json");
    let usage = dir.join("usage.json");
    let limit = UsageLimit::TimeLimit { minutes: 5, period: Period::Daily, sharing: Default::default() };
    leko_core::store::save(&store, &NativeStore { version: 1, rules: vec![usage_rule(limit)] }).unwrap();
    let mut mock = MockExecutor::default();
    mock.foreground = watching();
    run_tick(&store, &usage, "2026-01-01T12:00:00Z", &mut mock);
    run_tick(&store, &usage, "2026-01-01T12:01:00Z", &mut mock);
    let saved = leko_core::services::load_usage_state(&usage).unwrap();
    assert_eq!(saved.rules["r1"].active_seconds, 60);
    assert_eq!(saved.rules["r1"].sessions, 1);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn time_and_session_limits_enforce_when_exhausted() {
    let dir = std::env::temp_dir().join(format!("leko-usage-enf-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let store = dir.join("store.json");
    let usage = dir.join("usage.json");
    let t_rule = usage_rule(UsageLimit::TimeLimit { minutes: 1, period: Period::Daily, sharing: Default::default() });
    leko_core::store::save(&store, &NativeStore { version: 1, rules: vec![t_rule] }).unwrap();
    let mut mock = MockExecutor::default();
    mock.apps.push(ObservedApp { pid: 21, bundle: Some("com.example.Bad".into()) });
    mock.foreground = watching();
    run_tick(&store, &usage, "2026-01-01T12:00:00Z", &mut mock);
    assert!(mock.terminated.is_empty(), "enforced before time budget expired");
    run_tick(&store, &usage, "2026-01-01T12:01:00Z", &mut mock);
    assert_eq!(mock.terminated, vec!["com.example.Bad".to_string()]);

    let s_rule = usage_rule(UsageLimit::SessionLimit { max_sessions: 1, period: Period::Daily });
    let u2 = dir.join("usage2.json");
    leko_core::store::save(&store, &NativeStore { version: 1, rules: vec![s_rule] }).unwrap();
    mock.terminated.clear();
    run_tick(&store, &u2, "2026-01-01T12:00:00Z", &mut mock);
    assert!(mock.terminated.is_empty(), "first open session should stay allowed");
    mock.foreground = None;
    run_tick(&store, &u2, "2026-01-01T12:00:10Z", &mut mock);
    mock.foreground = watching();
    run_tick(&store, &u2, "2026-01-01T12:00:20Z", &mut mock);
    assert_eq!(mock.terminated, vec!["com.example.Bad".to_string()]);
    fs::remove_dir_all(dir).unwrap();
}

fn call(args: &[&str]) -> (i32, String, String) {
    let raw: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = leko_cli::run(&raw, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

#[test]
fn self_claimed_proof_and_pass_flags_are_refused_with_usage_and_exit_2() {
    let claims = [("edit-rule", "--proof-typing"), ("edit-rule", "--proof-task"), ("delete-rule", "--proof-password"),
        ("toggle-custom-rule", "--proof-verifier"), ("disable-pack", "--proof-typing"), ("request-pass", "--elapsed-seconds"),
        ("request-pass", "--pass"), ("request-pass", "--engagement-pass"), ("request-pass", "--rest-of-day")];
    for (command, claim) in claims {
        let (code, out, err) = call(&[command, "--store", "/nonexistent/leko-never-written.json", "--id", "r1", claim, "1"]);
        assert_eq!((code, out.as_str()), (2, ""), "{command} {claim}");
        assert!(err.starts_with(&format!("The flag {claim} is not taken.")) && err.contains("Usage: leko"), "{err}");
    }
}

#[test]
fn countdowns_flags_validate_streams_and_empty_stores() {
    let dir = std::env::temp_dir().join(format!("leko-cli-cd-args-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let store = dir.join("store.json");
    let flag = store.to_str().unwrap();
    for bad in [&["countdowns", "--store"][..], &["countdowns", "--store", flag, "--at", "not-a-timestamp"][..]] {
        let (code, out, err) = call(bad);
        assert_ne!(code, 0, "expected non-zero for {:?}", bad);
        assert!(out.is_empty() && !err.is_empty(), "{:?}", bad);
    }
    let empty = dir.join("empty.json");
    leko_core::store::save(&empty, &NativeStore { version: 1, rules: vec![] }).unwrap();
    let path = empty.to_str().unwrap();
    for _ in 0..2 {
        let (code, out, err) = call(&["countdowns", "--store", path, "--at", "2026-01-01T00:00:00Z", "--json"]);
        assert_eq!(code, 0, "{}", err);
        assert!(err.is_empty());
        let parsed: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
        assert_eq!(parsed["countdowns"].as_array().unwrap().len(), 0);
        assert!(parsed["soonest"].is_null());
    }
    let (hcode, hout, herr) = call(&["countdowns", "--store", path, "--at", "2026-01-01T00:00:00Z"]);
    assert_eq!(hcode, 0, "{}", herr);
    assert!(hout.contains("Countdowns: None"));
    fs::remove_dir_all(dir).unwrap();
}
