use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use leko_cli::arguments::parse;
use leko_cli::daily_driver::{commands as daily, Paths};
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

    for bad in [
        &["countdowns", "--store"][..],
        &["countdowns", "--store", flag, "--at", "not-a-timestamp"][..],
    ] {
        let (code, out, err) = call(bad);
        assert_ne!(code, 0, "expected non-zero for {:?}", bad);
        assert!(out.is_empty(), "expected empty stdout for {:?}", bad);
        assert!(!err.is_empty(), "expected stderr message for {:?}", bad);
    }

    let empty = dir.join("empty.json");
    leko_core::store::save(&empty, &leko_core::store::NativeStore { version: 1, rules: vec![] }).unwrap();
    for _ in 0..2 {
        let (code, out, err) = call(&["countdowns", "--store", empty.to_str().unwrap(), "--at", "2026-01-01T00:00:00Z", "--json"]);
        assert_eq!(code, 0, "{}", err);
        assert!(err.is_empty());
        let parsed: serde_json::Value = serde_json::from_str(out.trim()).unwrap();
        assert_eq!(parsed["countdowns"].as_array().unwrap().len(), 0);
        assert!(parsed["soonest"].is_null());
    }
    let (hcode, hout, herr) = call(&["countdowns", "--store", empty.to_str().unwrap(), "--at", "2026-01-01T00:00:00Z"]);
    assert_eq!(hcode, 0, "{}", herr);
    assert!(hout.contains("Countdowns: None"));
    fs::remove_dir_all(dir).unwrap();
}

fn text(bytes: &[u8]) -> String { String::from_utf8(bytes.to_vec()).unwrap() }
fn parsed(args: &[&str]) -> leko_cli::arguments::CliArgs {
    parse(&args.iter().map(|s| s.to_string()).collect::<Vec<String>>()).unwrap()
}
const BINARIES: [&str; 5] = ["leko", "leko-pill", "leko-daemon", "glide-eval-cli", "leko-voice"];
fn fake_target(paths: &Paths) {
    let release = paths.target_dir.join("release");
    fs::create_dir_all(&release).unwrap();
    for name in BINARIES { fs::write(release.join(name), b"binary").unwrap(); }
}

#[test]
fn agent_subcommands_manage_three_launch_agents() {
    println!("agent subcommands manage three launch agents");
    let dir = temp_dir("daily-agents"); let paths = Paths::for_test(&dir); fake_target(&paths);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    daily::agent(&parsed(&["agent", "install", "--json"]), &mut out, &mut err, &paths).unwrap();
    let preview: serde_json::Value = serde_json::from_str(text(&out).trim()).unwrap(); assert_eq!(preview["applied"], false); assert!(!paths.launch_agents_dir.exists());
    (out, err) = (Vec::new(), Vec::new()); daily::agent(&parsed(&["agent", "install", "--write", "--json"]), &mut out, &mut err, &paths).unwrap();
    assert!(err.is_empty()); assert_eq!(fs::read_dir(&paths.launch_agents_dir).unwrap().count(), 3);
    let enf = fs::read_to_string(paths.plist_path("com.leko.enforcer")).unwrap(); assert!(enf.contains("--pill-events") && enf.contains("KeepAlive") && enf.contains("com.leko.enforcer"));
    let daemon = fs::read_to_string(paths.plist_path("com.leko.daemon")).unwrap(); let port = format!("8{}", 765); assert!(daemon.contains(&port) && daemon.contains("leko-daemon"));
    let pill = fs::read_to_string(paths.plist_path("com.leko.pill")).unwrap();
    for part in ["leko-voice", "--ui", "LimitLoadToSessionType", "Aqua", "LEKO_STT_BACKEND", "kroko", "LEKO_KROKO_MODEL_DIR", "LEKO_BACKGROUND_DICTATION"] { assert!(pill.contains(part), "missing {}", part); }
    (out, err) = (Vec::new(), Vec::new()); daily::agent(&parsed(&["agent", "status", "--json"]), &mut out, &mut err, &paths).unwrap();
    let status: serde_json::Value = serde_json::from_str(text(&out).trim()).unwrap(); assert_eq!(status["services"].as_array().unwrap().len(), 3);
    assert!(status["services"].as_array().unwrap().iter().all(|s| s["present"] == true && s["plist"].is_string()));
    (out, err) = (Vec::new(), Vec::new()); daily::agent(&parsed(&["agent", "uninstall", "--write", "--json"]), &mut out, &mut err, &paths).unwrap();
    assert_eq!(fs::read_dir(&paths.launch_agents_dir).unwrap().count(), 0); fs::remove_dir_all(dir).unwrap();
}

#[test]
fn agent_install_is_idempotent_and_preview_by_default() {
    println!("agent install is idempotent and preview by default");
    let dir = temp_dir("daily-idempotent"); let paths = Paths::for_test(&dir); fake_target(&paths);
    let (mut out, mut err) = (Vec::new(), Vec::new());
    daily::agent(&parsed(&["agent", "install", "--json"]), &mut out, &mut err, &paths).unwrap();
    assert!(text(&out).contains("\"applied\":false") && !paths.launch_agents_dir.exists() && !paths.bin_dir.exists());
    (out, err) = (Vec::new(), Vec::new()); daily::agent(&parsed(&["agent", "install", "--write"]), &mut out, &mut err, &paths).unwrap();
    assert!(text(&out).contains("Installed 3")); let before = fs::read(paths.plist_path("com.leko.pill")).unwrap();
    (out, err) = (Vec::new(), Vec::new()); daily::agent(&parsed(&["agent", "install", "--write", "--json"]), &mut out, &mut err, &paths).unwrap();
    let repeat: serde_json::Value = serde_json::from_str(text(&out).trim()).unwrap(); assert_eq!(repeat["unchanged"].as_array().unwrap().len(), 3);
    assert_eq!(fs::read(paths.plist_path("com.leko.pill")).unwrap(), before);
    fs::write(paths.plist_path("com.leko.daemon"), "unrelated").unwrap(); (out, err) = (Vec::new(), Vec::new());
    assert!(daily::agent(&parsed(&["agent", "install", "--write"]), &mut out, &mut err, &paths).is_err());
    assert!(out.is_empty() && fs::read_to_string(paths.plist_path("com.leko.daemon")).unwrap() == "unrelated");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn install_entry_point_places_binaries_on_configured_bin_dir() {
    println!("install entry point places binaries on configured bin dir");
    let dir = temp_dir("daily-bin"); let paths = Paths::for_test(&dir); fake_target(&paths);
    let debug = paths.target_dir.join("debug"); fs::create_dir_all(&debug).unwrap();
    for name in BINARIES { fs::write(debug.join(name), b"stale").unwrap(); }
    let custom = dir.join("custom-bin"); let bin = custom.to_str().unwrap();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let install = parsed(&["agent", "install", "--write", "--bin-dir", bin, "--json"]);
    daily::agent(&install, &mut out, &mut err, &paths).unwrap();
    let value: serde_json::Value = serde_json::from_str(text(&out).trim()).unwrap(); assert_eq!(value["binaries"]["changed"].as_array().unwrap().len(), 5);
    for name in BINARIES { assert_eq!(fs::read_link(custom.join(name)).unwrap(), paths.target_dir.join("release").join(name)); }
    assert!(fs::symlink_metadata(paths.bin_dir.join("leko")).is_err());
    (out, err) = (Vec::new(), Vec::new()); let remove = parsed(&["agent", "uninstall", "--write", "--bin-dir", bin, "--json"]);
    daily::agent(&remove, &mut out, &mut err, &paths).unwrap();
    assert!(BINARIES.iter().all(|name| !custom.join(name).exists()) && paths.target_dir.join("release/leko").exists());
    fs::remove_dir_all(dir).unwrap();
}
