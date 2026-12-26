use std::fs;
use std::path::PathBuf;
use leko_cli::arguments::parse;
use leko_cli::daily_driver::{commands as daily, Paths};

fn temp_dir(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("leko-cli-args-{}-{}", std::process::id(), label));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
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
    // Only the pill runs at app priority; the two helpers in the background keep the usual limits.
    assert!(pill.contains("<key>ProcessType</key>\n  <string>Interactive</string>"), "the pill service must be interactive");
    assert!(!enf.contains("ProcessType") && !daemon.contains("ProcessType"));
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
