use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use leko_cli::arguments::parse;
use leko_cli::services::enforcement_loop::enforce_with;
use leko_cli::services::os_executor::{MockExecutor, ObservedApp};
use leko_core::models::{Penalty, Schedule, Seal, Target};
use leko_core::TechnologyManagementRule;

fn call(args: &[&str]) -> (i32, String, String) {
    let raw: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = leko_cli::run(&raw, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

fn temp_dir(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("leko-cli-args-{}-{}", std::process::id(), label));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn only_canonical_rule_and_infrastructure_commands_are_accepted() {
    for legacy in ["add-block", "session", "switch-off", "status", "edit-block", "delay"] {
        let (code, out, err) = call(&[legacy]);
        assert_eq!(code, 2, "legacy command {} was accepted", legacy);
        assert!(out.is_empty());
        assert!(err.contains("legacy command"));
    }
    let (code, _, err) = call(&["nonsense"]);
    assert_eq!(code, 2);
    assert!(err.contains("Unknown command"));

    let (code, out, err) = call(&["settings", "--json"]);
    assert_eq!(code, 0, "{}", err);
    assert!(out.contains("shadow_mode"));

    let (code, _, err) = call(&["create-rule", "--open-hours", "09:00"]);
    assert_eq!(code, 2);
    assert!(err.contains("legacy flag"));

    let (code, _, _) = call(&["create-rule"]);
    assert_eq!(code, 2);
}

#[test]
fn wrong_or_missing_arguments_print_usage_to_stderr_and_exit_non_zero() {
    let (code, out, err) = call(&[]);
    assert_eq!(code, 2);
    assert!(out.is_empty());
    assert!(err.contains("Usage:"));

    let (code, out, err) = call(&["create-rule", "--name"]);
    assert_eq!(code, 2);
    assert!(out.is_empty());
    assert!(err.contains("needs a value"));

    let (code, out, err) = call(&["create-rule", "--store", "--name", "x"]);
    assert_eq!(code, 2);
    assert!(out.is_empty());
    assert!(err.contains("needs a value"));

    let (code, out, err) = call(&["show-rule", "--id", "missing", "--store", "does-not-exist.json"]);
    assert_eq!(code, 1);
    assert!(out.is_empty());
    assert!(!err.is_empty());
    for bad in [vec!["agent"], vec!["agent", "bogus"], vec!["settings", "theme"], vec!["settings", "anchor", "sideways"]] {
        let (code, out, err) = call(&bad);
        assert_ne!(code, 0, "bad arguments {:?} were accepted", bad);
        assert!(out.is_empty());
        assert!(!err.is_empty());
    }
}

#[test]
fn repeated_and_empty_input_commands_are_safe_and_idempotent() {
    let dir = temp_dir("idempotent");
    let store = dir.join("store.json");
    let path = store.to_str().unwrap();
    let target = r#"{"kind":"specific_apps","apps":["notes"]}"#;
    let command = [
        "create-rule", "--store", path, "--id", "r1", "--name", "Study",
        "--target", target, "--penalty", r#""force_close_penalty""#,
        "--at", "2026-01-01T00:00:00Z",
    ];

    let (first, out, err) = call(&command);
    assert_eq!(first, 0, "{} {}", out, err);
    let (second, _, err) = call(&command);
    assert_eq!(second, 1);
    assert!(err.contains("already exists"));

    let (code, out, _) = call(&["list-rules", "--store", path]);
    assert_eq!(code, 0);
    assert!(out.contains("1"));

    let empty = dir.join("empty.json");
    let (code, out, _) = call(&["list-rules", "--store", empty.to_str().unwrap()]);
    assert_eq!(code, 0);
    assert!(out.contains("No rules"));

    fs::remove_dir_all(dir).unwrap();
}

fn enforce_rule(target: Target) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: "r1".to_string(),
        name: "Study".to_string(),
        enabled: true,
        target,
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass: Default::default(),
        seal: Seal::default(),
        created_at: "2026-01-01T00:00:00Z".to_string(),
        updated_at: "2026-01-01T00:00:00Z".to_string(),
    }
}

#[test]
fn once_and_dry_run_flags_keep_tests_safe() {
    let dir = temp_dir("loop-flags");
    let store = dir.join("store.json");
    let rule = enforce_rule(Target::SpecificApps { apps: vec!["com.example.Bad".to_string()] });
    leko_core::store::save(&store, &leko_core::store::NativeStore { version: 1, rules: vec![rule] }).unwrap();
    let path = store.to_str().unwrap();
    let argv = ["enforce", path, "--once", "--dry-run", "--at", "2026-01-01T12:00:00Z"]
        .iter().map(|value| value.to_string()).collect::<Vec<String>>();
    let parsed = parse(&argv).unwrap();
    let mut mock = MockExecutor::default();
    mock.apps.push(ObservedApp { pid: 20, bundle: Some("com.example.Bad".to_string()) });
    let mut out = Vec::new();
    let mut err = Vec::new();
    assert!(enforce_with(&parsed, &mut out, &mut err, &mut mock).is_ok());
    assert!(mock.terminated.is_empty(), "a dry run called the OS executor");
    assert!(String::from_utf8(err).unwrap().contains("Dry run"));
}

#[test]
fn usage_and_streams_follow_the_cli_contract() {
    let (code, out, err) = call(&["enforce"]);
    assert_eq!(code, 2);
    assert!(out.is_empty());
    assert!(err.contains("Usage:"));

    let dir = temp_dir("loop-usage");
    let store = dir.join("store.json");
    leko_core::store::save(&store, &leko_core::store::NativeStore { version: 1, rules: vec![] }).unwrap();
    let (code, out, err) = call(&["enforce", store.to_str().unwrap(), "--once",
                                  "--interval-ms", "not-a-number"]);
    assert_eq!(code, 2);
    assert!(out.is_empty());
    assert!(err.contains("whole number"));
}

#[test]
fn repeated_and_empty_enforce_requests_are_safe() {
    let dir = temp_dir("loop-repeat");
    let store = dir.join("store.json");
    leko_core::store::save(&store, &leko_core::store::NativeStore { version: 1, rules: vec![] }).unwrap();
    let path = store.to_str().unwrap();
    let run_once = || {
        let argv = ["enforce", path, "--once", "--at", "2026-01-01T12:00:00Z"]
            .iter().map(|value| value.to_string()).collect::<Vec<String>>();
        let parsed = parse(&argv).unwrap();
        let mut mock = MockExecutor::default();
        let mut out = Vec::new();
        let mut err = Vec::new();
        let result = enforce_with(&parsed, &mut out, &mut err, &mut mock);
        (result.is_ok(), String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
    };
    let first = run_once();
    let second = run_once();
    assert!(first.0);
    assert!(second.0);
    assert_eq!(first.1, second.1);
    assert!(first.1.contains("Enforcement ticks: 1"));
}

#[test]
fn pass_and_delete_usage_and_streams() {
    let (code, out, err) = call(&["request-pass"]);
    assert_eq!(code, 2);
    assert!(out.is_empty());
    assert!(err.contains("--id"));

    let (code, out, err) = call(&["delete-rule"]);
    assert_eq!(code, 2);
    assert!(out.is_empty());
    assert!(err.contains("--id"));

    let raw: Vec<OsString> = ["list-addons"].iter().map(OsString::from).collect();
    let mut out = Vec::new();
    let mut err = Vec::new();
    assert_eq!(leko_cli::run(&raw, &mut out, &mut err), 0);
    assert!(String::from_utf8(err).unwrap().is_empty());
}

#[test]
fn usage_tracker_and_engagement_flags_validate_streams() {
    let dir = temp_dir("m9-streams");
    let store = dir.join("store.json");
    let flag = store.to_str().unwrap();
    for bad in [
        &["create-rule", "--store", flag, "--id", "r1", "--name", "N", "--engagement-pass"][..],
        &["create-rule", "--store", flag, "--id", "r1", "--name", "N", "--engagement-pass", "--engagement-targets", "notes", "--engagement-seconds", "0"][..],
        &["enforce", flag, "--once", "--session-debounce-seconds", "bad"][..],
    ] {
        let (code, out, err) = call(bad);
        assert_eq!((code, out.is_empty(), err.is_empty()), (2, true, false), "{:?}", bad);
    }

    let ok_create = call(&[
        "create-rule", "--store", flag, "--id", "r1", "--name", "N",
        "--target", r#"{"kind":"specific_apps","apps":["notes"]}"#,
        "--penalty", r#""force_close_penalty""#,
        "--at", "2026-01-01T00:00:00Z",
    ]);
    assert_eq!(ok_create.0, 0, "{}", ok_create.2);
    for bad in [
        &["check-status", "--store", flag, "--id", "r1", "--used-minutes", "bad"][..],
    ] {
        let (code, out, err) = call(bad);
        assert_eq!((code, out.is_empty(), err.is_empty()), (2, true, false), "{:?}", bad);
    }
    let (code, out, err) = call(&["check-status", "--store", flag, "--id", "r1", "--at", "2026-01-01T00:00:00Z", "--json"]);
    assert_eq!(code, 0, "{}", err);
    assert!(err.is_empty());
    assert!(serde_json::from_str::<serde_json::Value>(out.trim()).is_ok());
    fs::remove_dir_all(dir).unwrap();
}

/// AC-005: "old command and flag names still work but usage shows only the new names"
#[test]
fn old_command_and_flag_names_still_work_but_usage_shows_only_the_new_names() {
    let usage = leko_cli::arguments::usage();
    for new in ["list-policy-packs", "enable-policy-pack", "disable-policy-pack", "add-custom-website-rule",
        "list-custom-website-rules", "toggle-custom-website-rule", "remove-custom-website-rule",
        "start-pomodoro-schedule", "rules import", "custom-verifier"] {
        assert!(usage.contains(new), "usage lacks {new}");
    }
    for old in ["list-packs", "enable-pack", "disable-pack", "add-custom-rule", "list-custom-rules", "start-pomodoro|", "pin-addon", "--store"] {
        assert!(!usage.contains(old), "usage still lists {old}");
    }
    let dir = temp_dir("old-names");
    let file = dir.join("rules.json");
    let flag = file.to_str().unwrap();
    for (old, new) in [("list-packs", "list-policy-packs"), ("enable-pack", "enable-policy-pack")] {
        let extra: &[&str] = if old == "list-packs" { &["--json"] } else { &["--id", "gaming"] };
        let mut left = vec![old, "--store", flag];
        let mut right = vec![new, "--rules-file", flag];
        left.extend_from_slice(extra);
        right.extend_from_slice(extra);
        let (old_code, _, old_err) = call(&left);
        assert_eq!(old_code, 0, "{old}: {old_err}");
        assert_eq!(call(&right).0, 0, "{new}");
    }
    let text = parsed_args(&["add-custom-rule", "--text", "x", "--yes-desc", "a", "--no-desc", "b", "--store", "f"]);
    assert_eq!(text.command, "add-custom-website-rule");
    for key in ["yes-description", "no-description", "rules-file"] {
        assert!(text.flags.contains_key(key), "{key} missing");
    }
    let pass = parsed_args(&["create-rule", "--pass-minutes", "5", "--pass-cap", "2", "--rest-of-day", "--engagement-seconds", "9"]);
    for key in ["timed-pass-minutes", "limited-passes", "rest-of-day-pass", "engagement-pass-seconds"] {
        assert!(pass.flags.contains_key(key), "{key} missing");
    }
    assert_eq!(parsed_args(&["start-pomodoro", "--id", "r"]).command, "start-pomodoro-schedule");
    let verifier = parsed_args(&["custom-verifier", "list"]);
    assert_eq!(verifier.command, "list-addons");
    let import = parsed_args(&["rules", "import"]);
    assert_eq!((import.command.as_str(), import.subcommand.as_deref()), ("settings", Some("import")));
    fs::remove_dir_all(dir).unwrap();
    println!("old command and flag names still work but usage shows only the new names: ok");
}

fn parsed_args(args: &[&str]) -> leko_cli::arguments::CliArgs {
    parse(&args.iter().map(|s| s.to_string()).collect::<Vec<String>>()).unwrap()
}

/// AC-006: "a wrong or missing argument prints usage and exits non zero"
#[test]
fn a_wrong_or_missing_argument_prints_usage_and_exits_non_zero() {
    let dir = temp_dir("usage-errors");
    let flag = dir.join("rules.json");
    let flag = flag.to_str().unwrap();
    let cases: Vec<Vec<&str>> = vec![
        vec![],
        vec!["enable-policy-pack", "--rules-file", flag],
        vec!["enable-pack", "--store", flag],
        vec!["enable-pack", "--store"],
        vec!["list-policy-packs", "--rules-file"],
        vec!["list-packs", "--store"],
        vec!["enable-policy-pack", "--id"],
        vec!["rules"],
        vec!["rules", "nope"],
        vec!["custom-verifier"],
        vec!["enable-policy-pack", "--rules-file", flag, "--id", "gaming", "stray"],
    ];
    for args in cases {
        let (code, out, err) = call(&args);
        assert_ne!(code, 0, "{args:?}");
        assert!(out.is_empty(), "{args:?} wrote to stdout: {out}");
        assert!(err.contains("Usage"), "{args:?} printed no usage: {err}");
        assert_eq!(err.trim().lines().count(), 1, "{args:?} printed more than one line: {err}");
    }
    assert!(!dir.join("rules.json").exists(), "a refused command made a rules file");
    fs::remove_dir_all(dir).unwrap();
    println!("a wrong or missing argument prints usage and exits non zero: ok");
}

/// AC-008: "turning a policy pack on twice is safe and says it was already on"
#[test]
fn turning_a_policy_pack_on_twice_is_safe_and_says_it_was_already_on() {
    let dir = temp_dir("pack-twice");
    let file = dir.join("rules.json");
    let flag = file.to_str().unwrap();
    let off = call(&["disable-policy-pack", "--rules-file", flag, "--id", "gaming"]);
    assert_eq!(off.0, 0, "{}", off.2);
    assert!(off.1.contains("already off"), "{}", off.1);
    let first = call(&["enable-policy-pack", "--rules-file", flag, "--id", "gaming"]);
    assert_eq!(first.0, 0, "{}", first.2);
    let saved = fs::read(&file).unwrap();
    let second = call(&["enable-policy-pack", "--rules-file", flag, "--id", "gaming"]);
    assert_eq!(second.0, 0, "{}", second.2);
    assert!(second.1.contains("already on"), "{}", second.1);
    assert_eq!(fs::read(&file).unwrap(), saved, "the second run changed the file");
    let list = call(&["list-policy-packs", "--rules-file", flag, "--json"]);
    let packs: serde_json::Value = serde_json::from_str(list.1.trim()).unwrap();
    assert_eq!(packs.as_array().unwrap().iter().filter(|pack| pack["id"] == "games" || pack["id"] == "gaming").count(), 1);
    let again = call(&["disable-policy-pack", "--rules-file", flag, "--id", "gaming"]);
    let twice = call(&["disable-policy-pack", "--rules-file", flag, "--id", "gaming"]);
    assert_eq!((again.0, twice.0), (0, 0));
    assert!(twice.1.contains("already off"), "{}", twice.1);
    fs::remove_dir_all(dir).unwrap();
    println!("turning a policy pack on twice is safe and says it was already on: ok");
}
