use std::fs;
use std::path::{Path, PathBuf};

use leko_cli::arguments::parse;
use leko_cli::commands::proofs::run_scripted;
use leko_core::models::{
    CustomVerifierSpec, Pass, PassCap, PassLength, PassRequirement, Seal,
};
use leko_core::services::load_pass_state;
use leko_core::store::load;

use crate::{echoed, rule, save_rules, scripted, temp_dir};

fn call(args: &[&str]) -> (i32, String, String) {
    let raw: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = leko_cli::run(&raw, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

/// `request-pass` on a clock that starts at `start`, with no typed answers.
fn at(start: &str, args: &[&str]) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run_scripted(args, &[], start, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

fn earned(requirement: PassRequirement, cap: PassCap) -> Pass {
    Pass::EarnPass { requirement, length: PassLength::TimedPass { minutes: 1 }, cap }
}

/// A store with one rule `r1` holding `pass`, and the pass-state path next to it.
fn store_with(label: &str, pass: Pass) -> (PathBuf, PathBuf) {
    let dir = temp_dir(&format!("pass-{label}"));
    let store = save_rules(&dir, vec![rule("r1", Seal::NoSeal, pass)]);
    (store, dir.join("pass-state.json"))
}

fn request(store: &Path, state: &Path) -> Vec<String> {
    ["request-pass", "--store", store.to_str().unwrap(), "--id", "r1", "--pass-state", state.to_str().unwrap(), "--json"]
        .iter()
        .map(|value| value.to_string())
        .collect()
}

fn granted(state: &Path) -> bool {
    load_pass_state(state).map(|saved| saved.passes.contains_key("r1")).unwrap_or(false)
}

#[test]
fn request_pass_uses_only_the_rules_own_pass_and_real_checks() {
    let (store, state) = store_with("own", earned(PassRequirement::CountdownPass { wait_seconds: 5 }, PassCap::UnlimitedPasses));
    let before = fs::read(&store).unwrap();
    let argv = request(&store, &state);
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    for extra in [&["--pass", r#"{"kind":"no_pass"}"#][..], &["--elapsed-seconds", "999"], &["--pass-minutes", "60"]] {
        let mut args = argv.clone();
        args.extend_from_slice(extra);
        let (code, out, err) = scripted(&args, &[]);
        assert_eq!((code, out.as_str()), (2, ""), "{extra:?}: {err}");
        assert!(err.contains("is not taken"), "{err}");
        assert!(!granted(&state), "{extra:?} granted a pass");
    }
    let (code, out, err) = scripted(&argv, &[]);
    assert_eq!(code, 0, "{err}");
    let value: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!((value["active"].as_bool(), value["waited_ms"].as_u64()), (Some(true), Some(5000)), "a real wait ran");
    assert!(granted(&state));
    assert_eq!(fs::read(&store).unwrap(), before, "earning a pass never edits the rule");

    for requirement in [PassRequirement::PhysicalPass, PassRequirement::MentalPass] {
        let (store, state) = store_with("unchecked", earned(requirement, PassCap::UnlimitedPasses));
        let argv = request(&store, &state);
        let (code, _, err) = scripted(&argv.iter().map(String::as_str).collect::<Vec<_>>(), &[]);
        assert!(code == 1 && err.contains("cannot run yet"), "{err}");
        assert!(!granted(&state), "a check Leko cannot run never grants a pass");
    }

    let (store, state) = store_with("typing", earned(PassRequirement::TypingPass, PassCap::UnlimitedPasses));
    let argv = request(&store, &state);
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    for (label, (code, _, err)) in [("closed stdin", scripted(&argv, &[])), ("typo", echoed(&argv, true, 60)),
        ("too fast", echoed(&argv, false, 0))] {
        assert_eq!(code, 1, "{label}: {err}");
        assert!(!granted(&state), "{label} granted a pass");
    }
    let (code, _, err) = echoed(&argv, false, 60);
    assert_eq!(code, 0, "{err}");
    assert!(granted(&state), "the typed challenge earns the pass");

    let spec = CustomVerifierSpec { addon_id: "missing-addon".into(), sha256: "0".repeat(64), config: serde_json::json!({}) };
    let (store, state) = store_with("verifier", earned(PassRequirement::CustomVerifier(spec), PassCap::UnlimitedPasses));
    let argv = request(&store, &state);
    let (code, _, err) = scripted(&argv.iter().map(String::as_str).collect::<Vec<_>>(), &[]);
    assert_eq!(code, 1, "a verifier that cannot run is not satisfied: {err}");
    assert!(!granted(&state));

    let (store, state) = store_with("none", Pass::NoPass);
    let argv = request(&store, &state);
    let (code, _, err) = scripted(&argv.iter().map(String::as_str).collect::<Vec<_>>(), &[]);
    assert_eq!((code, err.trim()), (1, "This rule has no pass, so none can be earned."));
    assert!(matches!(load(&store).unwrap().rules[0].pass, Pass::NoPass));
}

#[test]
fn repeated_pass_requests_obey_the_cap() {
    let (store, state) = store_with("cap", earned(PassRequirement::CountdownPass { wait_seconds: 1 }, PassCap::LimitedPasses { max_per_window: 2 }));
    let argv = request(&store, &state);
    let argv: Vec<&str> = argv.iter().map(String::as_str).collect();
    assert_eq!(scripted(&argv, &[]).0, 0);
    assert_eq!(scripted(&argv, &[]).0, 0);
    let (code, _, err) = scripted(&argv, &[]);
    assert!(code == 1 && err.contains("cap"), "the third pass in one day is refused: {err}");
}

#[test]
fn engagement_pass_records_after_focus_requirement() {
    let dir = std::env::temp_dir().join(format!("leko-cli-eng-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let store = dir.join("store.json");
    let flag = store.to_str().unwrap();

    let created = call(&[
        "create-rule", "--store", flag, "--id", "eng", "--name", "Earn",
        "--target", r#"{"kind":"specific_apps","apps":["com.example.Bad"]}"#,
        "--penalty", r#""force_close_penalty""#,
        "--engagement-pass", "--engagement-targets", "com.apple.Notes",
        "--engagement-seconds", "120", "--pass-minutes", "15", "--pass-cap", "1",
        "--at", "2026-01-01T00:00:00Z",
    ]);
    assert_eq!(created.0, 0, "{} {}", created.1, created.2);
    let before = fs::read(&store).unwrap();

    let too_soon = at("2026-01-01T12:00:00Z", &["request-pass", "--store", flag, "--id", "eng"]);
    assert_eq!(too_soon.0, 1, "no tracked focus yet");
    assert!(too_soon.2.contains("0 completed"), "{}", too_soon.2);

    let pass_state = dir.join("store.pass-state.json");
    let usage_state = dir.join("store.usage-state.json");
    let mut mock = leko_cli::services::os_executor::MockExecutor::default();
    mock.foreground = Some(leko_cli::services::os_executor::ForegroundActivity {
        bundle_id: Some("com.apple.Notes".into()), ..Default::default()
    });
    for at in ["2026-01-01T12:00:00Z", "2026-01-01T12:01:00Z", "2026-01-01T12:02:00Z"] {
        let argv = [
            "enforce", flag, "--once", "--pass-state", pass_state.to_str().unwrap(),
            "--usage-state", usage_state.to_str().unwrap(), "--at", at,
        ].iter().map(|s| s.to_string()).collect::<Vec<String>>();
        assert!(leko_cli::services::enforcement_loop::enforce_with(
            &parse(&argv).unwrap(), &mut Vec::new(), &mut Vec::new(), &mut mock
        ).is_ok());
    }
    assert!(load_pass_state(&pass_state).unwrap().passes.contains_key("eng"));
    assert_eq!(fs::read(&store).unwrap(), before);

    // Tracked focus reaches the goal again, but the one pass for today is already used.
    let mut usage = leko_core::services::load_usage_state(&usage_state).unwrap();
    usage.rules.get_mut("eng").unwrap().engagement_seconds = 120;
    leko_core::services::save_usage_state(&usage_state, &usage).unwrap();
    let capped = at("2026-01-01T13:00:00Z", &["request-pass", "--store", flag, "--id", "eng"]);
    assert_eq!(capped.0, 1);
    assert!(capped.2.contains("cap"), "got: {}", capped.2);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn engagement_pass_ignores_visible_background_apps() {
    let dir = std::env::temp_dir().join(format!("leko-cli-eng-bg-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let store = dir.join("store.json");
    let flag = store.to_str().unwrap();

    let created = call(&[
        "create-rule", "--store", flag, "--id", "eng", "--name", "Earn",
        "--target", r#"{"kind":"specific_apps","apps":["com.example.Bad"]}"#,
        "--penalty", r#""force_close_penalty""#,
        "--engagement-pass", "--engagement-targets", "com.apple.Notes",
        "--engagement-seconds", "60", "--pass-minutes", "15", "--pass-cap", "1",
        "--at", "2026-01-01T00:00:00Z",
    ]);
    assert_eq!(created.0, 0, "{} {}", created.1, created.2);

    let pass_state = dir.join("store.pass-state.json");
    let usage_state = dir.join("store.usage-state.json");
    let mut mock = leko_cli::services::os_executor::MockExecutor::default();
    mock.foreground = Some(leko_cli::services::os_executor::ForegroundActivity {
        bundle_id: Some("com.apple.Safari".into()),
        visible_apps: vec!["com.apple.Safari".into(), "com.apple.Notes".into()],
        ..Default::default()
    });
    for at in ["2026-01-01T12:00:00Z", "2026-01-01T12:01:00Z", "2026-01-01T12:02:00Z"] {
        let argv = [
            "enforce", flag, "--once", "--pass-state", pass_state.to_str().unwrap(),
            "--usage-state", usage_state.to_str().unwrap(), "--at", at,
        ].iter().map(|s| s.to_string()).collect::<Vec<String>>();
        assert!(leko_cli::services::enforcement_loop::enforce_with(
            &parse(&argv).unwrap(), &mut Vec::new(), &mut Vec::new(), &mut mock
        ).is_ok());
    }
    let usage = leko_core::services::load_usage_state(&usage_state).unwrap();
    assert_eq!(usage.rules["eng"].engagement_seconds, 0);
    assert!(!load_pass_state(&pass_state).unwrap().passes.contains_key("eng"));
    fs::remove_dir_all(dir).unwrap();
}
