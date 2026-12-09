//! `leko browser-status`, the host manifest repair and the enforcer LaunchAgent, all on temp folders.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use leko_cli::browser_guard::host_install::repair_manifests;
use leko_cli::daily_driver::{launch_agents, Paths};
use leko_core::enforcement::browser_guard::{
    countdown_path, events_path, heartbeat_dir, host_binary_path, pinned_origin, status_path, write_json_atomic, BrowserProtection,
    BrowserStatusEntry, GuardStatus, PINNED_GECKO_ID,
};

const NOW: i64 = 1_800_000_000_000;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("leko-status-{}-{}", std::process::id(), name));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn leko(home: &Path, support: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_leko"))
        .args(args)
        .env("HOME", home)
        .env("LEKO_PILL_CONFIG_DIR", support)
        .output()
        .unwrap()
}

fn entry(name: &str, protection: BrowserProtection, age: Option<i64>, closing: Option<i64>) -> BrowserStatusEntry {
    BrowserStatusEntry { bundle_id: format!("test.{name}"), name: name.into(), pid: 9, protection, heartbeat_age_ms: age, closing_in_s: closing }
}

#[test]
fn browser_status_lists_each_browser_and_rejects_bad_arguments() {
    let (home, support) = (temp("cli-home"), temp("cli-support"));
    let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let browsers = vec![
        entry("Vivaldi", BrowserProtection::Protected, Some(3_000), None),
        entry("Chrome", BrowserProtection::Unprotected, None, None),
        entry("Brave", BrowserProtection::StartingUp, None, None),
        entry("Arc", BrowserProtection::Closing, Some(20_000), Some(12)),
    ];
    write_json_atomic(&status_path(&support), &GuardStatus { written_at_ms: wall, armed: true, browsers }).unwrap();

    let plain = leko(&home, &support, &["browser-status"]);
    assert!(plain.status.success(), "{}", String::from_utf8_lossy(&plain.stderr));
    let text = String::from_utf8(plain.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 4, "{text}");
    assert!(lines[0].contains("Vivaldi") && lines[0].contains("Protected") && lines[0].contains("3 s ago"), "{}", lines[0]);
    assert!(lines[1].contains("Chrome") && lines[1].contains("Unprotected"), "{}", lines[1]);
    assert!(lines[2].contains("Brave") && lines[2].contains("Starting up"), "{}", lines[2]);
    assert!(lines[3].contains("Arc") && lines[3].contains("Closing in 12 s"), "{}", lines[3]);
    assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}') && !text.contains("starting_up"), "plain English only");

    let json = leko(&home, &support, &["browser-status", "--json"]);
    assert!(json.status.success());
    let parsed: Vec<BrowserStatusEntry> = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(parsed.len(), 4);
    assert_eq!(parsed[3].protection, BrowserProtection::Closing);
    assert_eq!(parsed[3].closing_in_s, Some(12));

    for bad in [vec!["browser-status", "--bogus"], vec!["browser-status", "extra"]] {
        let out = leko(&home, &support, &bad);
        assert_eq!(out.status.code(), Some(2), "{bad:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("Usage: leko browser-status [--json]"), "{bad:?}");
        assert!(out.stdout.is_empty(), "{bad:?}");
    }

    let repeated = leko(&home, &support, &["browser-status", "--json", "--json"]);
    assert!(!repeated.status.success() && repeated.stdout.is_empty());

    let before = fs::read(status_path(&support)).unwrap();
    leko(&home, &support, &["browser-status"]);
    assert_eq!(before, fs::read(status_path(&support)).unwrap(), "the command only reads");
    fs::remove_dir_all(home).unwrap();
    fs::remove_dir_all(support).unwrap();
}

#[test]
fn host_manifests_are_repaired_for_every_installed_browser_and_repair_is_idempotent() {
    let home = temp("manifests");
    for folder in [
        "Library/Application Support/Vivaldi",
        "Library/Application Support/BraveSoftware/Brave-Browser",
        "Library/Application Support/Arc/User Data",
        "Library/Application Support/Google/Chrome",
        "Library/Application Support/Mozilla",
    ] {
        fs::create_dir_all(home.join(folder)).unwrap();
    }
    let host = host_binary_path(&home);
    assert_eq!(host, home.join("bin/leko-nmh"));
    let first = repair_manifests(&home, &host, NOW).unwrap();
    for name in ["Vivaldi", "Brave", "Arc", "Chrome", "Firefox"] {
        assert!(first.contains(name), "{first}");
    }

    let manifests = [
        ("Library/Application Support/Vivaldi/NativeMessagingHosts/com.leko.enforcer.json", false),
        ("Library/Application Support/BraveSoftware/Brave-Browser/NativeMessagingHosts/com.leko.enforcer.json", false),
        ("Library/Application Support/Arc/User Data/NativeMessagingHosts/com.leko.enforcer.json", false),
        ("Library/Application Support/Google/Chrome/NativeMessagingHosts/com.leko.enforcer.json", false),
        ("Library/Application Support/Mozilla/NativeMessagingHosts/com.leko.enforcer.json", true),
    ];
    let mut bytes = Vec::new();
    for (relative, firefox) in manifests {
        let raw = fs::read(home.join(relative)).unwrap_or_else(|_| panic!("missing {relative}"));
        let json: serde_json::Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(json["name"], "com.leko.enforcer");
        assert_eq!(json["path"], home.join("bin/leko-nmh").to_str().unwrap());
        assert_eq!(json["type"], "stdio");
        if firefox {
            assert_eq!(json["allowed_extensions"], serde_json::json!([PINNED_GECKO_ID]));
            assert!(json.get("allowed_origins").is_none());
        } else {
            assert_eq!(json["allowed_origins"], serde_json::json!([pinned_origin()]));
            assert!(json.get("allowed_extensions").is_none());
        }
        bytes.push(raw);
    }

    let second = repair_manifests(&home, &host, NOW + 60_000).unwrap();
    assert!(second.to_lowercase().contains("already"), "a second run says already set up: {second}");
    for ((relative, _), before) in manifests.iter().zip(&bytes) {
        assert_eq!(&fs::read(home.join(relative)).unwrap(), before, "{relative} changed on the second run");
    }
    for absent in ["Edge", "Opera", "Chromium", "Safari"] {
        let any = walk(&home).iter().any(|path| path.to_string_lossy().contains(absent));
        assert!(!any, "{absent} is not installed, so it gets no folder or manifest");
    }
    assert_eq!(walk(&home).iter().filter(|p| p.ends_with("com.leko.enforcer.json")).count(), 5);
    fs::remove_dir_all(home).unwrap();
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap().flatten() {
        found.push(entry.path());
        if entry.path().is_dir() {
            found.extend(walk(&entry.path()));
        }
    }
    found
}

#[test]
fn the_enforcer_launch_agent_turns_the_browser_guard_on() {
    let root = temp("plist");
    let paths = Paths::for_test(&root);
    let plans = launch_agents::plan(&paths);
    let enforcer = plans.iter().find(|item| item.label == "com.leko.enforcer").expect("enforcer plist");
    let text = &enforcer.content;
    let argument = |value: &Path| format!("<string>{}</string>", value.display());
    for flag in ["--heartbeats", "--guard-events"] {
        assert!(text.contains(&format!("<string>{flag}</string>")), "{flag} missing:\n{text}");
    }
    assert!(text.contains(&argument(&heartbeat_dir(&paths.pill_config_dir))), "{text}");
    assert!(text.contains(&argument(&events_path(&paths.pill_config_dir))), "{text}");
    assert!(text.find("--heartbeats").unwrap() < text.find(&argument(&heartbeat_dir(&paths.pill_config_dir))).unwrap());
    assert!(!text.contains(countdown_path(&paths.pill_config_dir).to_str().unwrap()), "the countdown file is not a flag");
    let again = launch_agents::plan(&paths);
    assert_eq!(again[0].content, enforcer.content, "the plist is stable");
    fs::remove_dir_all(root).unwrap();
}
