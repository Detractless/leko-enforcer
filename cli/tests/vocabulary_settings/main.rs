use std::ffi::OsString;
use std::fs;

fn call(args: &[&str]) -> (i32, String, String) {
    let raw: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = leko_cli::run(&raw, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

fn text(bytes: &[u8]) -> String { String::from_utf8(bytes.to_vec()).unwrap() }

#[test]
fn pill_config_command_reads_and_writes_atomically() {
    println!("pill config command reads and writes atomically");
    let dir = std::env::temp_dir().join(format!("leko-cli-pill-config-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir); fs::create_dir_all(&dir).unwrap();
    let paths = leko_cli::daily_driver::Paths::for_test(&dir);
    let config = paths.pill_config_path(); fs::create_dir_all(&paths.pill_config_dir).unwrap();
    fs::write(&config, r#"{"theme":"dark","custom":"keep"}"#).unwrap();
    let run = |args: &[&str], out: &mut Vec<u8>, _err: &mut Vec<u8>| -> i32 {
        let parsed = leko_cli::arguments::parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap();
        match leko_cli::daily_driver::commands::settings(&parsed, out, &paths) { Ok(()) => 0, Err(e) => e.1 }
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(run(&["settings", "show", "--json"], &mut out, &mut err), 0); assert!(err.is_empty());
    let shown: serde_json::Value = serde_json::from_str(text(&out).trim()).unwrap();
    assert_eq!(shown["config"]["custom"], "keep"); assert_eq!(shown["config"]["theme"], "dark");
    assert_eq!(shown["config"]["anchor"], "bottom-center"); assert_eq!(shown["config"]["timerThresholdMinutes"], 15);
    (out, err) = (Vec::new(), Vec::new()); assert_eq!(run(&["settings", "theme", "light", "--json"], &mut out, &mut err), 0);
    assert!(err.is_empty()); let changed: serde_json::Value = serde_json::from_str(text(&out).trim()).unwrap();
    assert_eq!(changed["changed"], true); assert_eq!(changed["value"], "light");
    let saved = fs::read_to_string(&config).unwrap(); assert!(saved.contains("custom") && saved.contains("light"));
    (out, err) = (Vec::new(), Vec::new()); assert_ne!(run(&["settings", "theme", "blue", "--json"], &mut out, &mut err), 0);
    assert!(out.is_empty() && fs::read_to_string(&config).unwrap() == saved);
    (out, err) = (Vec::new(), Vec::new()); assert_ne!(run(&["settings", "timer-threshold", "0"], &mut out, &mut err), 0);
    assert!(fs::read_to_string(&config).unwrap() == saved);
    (out, err) = (Vec::new(), Vec::new()); assert_eq!(run(&["settings", "quiet-timer", "on", "--json"], &mut out, &mut err), 0);
    let quiet: serde_json::Value = serde_json::from_str(text(&out).trim()).unwrap(); assert_eq!(quiet["value"], true);
    fs::write(&config, "not json").unwrap(); (out, err) = (Vec::new(), Vec::new());
    assert_eq!(run(&["settings", "show", "--json"], &mut out, &mut err), 0);
    let recovered: serde_json::Value = serde_json::from_str(text(&out).trim()).unwrap();
    assert_eq!(recovered["corrupt"], true); assert_eq!(recovered["config"]["theme"], "dark");
    assert_eq!(fs::read_to_string(&config).unwrap(), "not json");
    fs::write(&config, &saved).unwrap(); let position = config.with_file_name("pill-position.json");
    fs::write(&position, "[1.0,2.0,3.0]").unwrap(); (out, err) = (Vec::new(), Vec::new());
    assert_eq!(run(&["settings", "anchor", "top-left", "--json"], &mut out, &mut err), 0);
    let anchor: serde_json::Value = serde_json::from_str(text(&out).trim()).unwrap();
    assert_eq!(anchor["positionCleared"], true); assert!(!position.exists());
    fs::write(&position, "[5.0,6.0,7.0]").unwrap(); (out, err) = (Vec::new(), Vec::new());
    assert_eq!(run(&["settings", "theme", "dark", "--json"], &mut out, &mut err), 0); assert!(position.exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn legacy_settings_subcommands_still_route_to_the_settings_service() {
    for action in ["path", "validate", "init", "import"] {
        let (code, out, err) = call(&["settings", action, "--json"]);
        assert_eq!(code, 0, "{} {}", action, err);
        assert!(out.contains("store_path"), "{}", action);
    }
    let (code, out, err) = call(&["settings", "bogus"]);
    assert_ne!(code, 0); assert!(out.is_empty()); assert!(!err.is_empty());
}
