//! `leko browser-status`, the host manifest repair and the enforcer LaunchAgent, all on temp folders.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use super::guard_fakes::{add_chromium_engine, make_app, SeenSystem, WEB_SCHEMES};
use leko_cli::arguments::CliArgs;
use leko_cli::browser_guard::browser_status::run_with;
use leko_cli::browser_guard::host_install::repair_manifests;
use leko_cli::browser_guard::running_browsers::{RunningApp, SeenApp};
use leko_cli::browser_guard::{GuardConfig, GuardRuntime};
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

fn manifest_at(home: &Path, relative: &str) -> PathBuf {
    home.join("Library/Application Support").join(relative).join("NativeMessagingHosts/com.leko.enforcer.json")
}

fn root_with_state(home: &Path, relative: &str) {
    let dir = home.join("Library/Application Support").join(relative);
    fs::create_dir_all(dir.join("Default")).unwrap();
    fs::write(dir.join("Local State"), r#"{"profile":{"info_cache":{}}}"#).unwrap();
}

#[test]
fn host_manifests_follow_every_found_root_and_reprovision_is_rate_limited() {
    let home = temp("roots-home");
    let support = temp("roots-support");
    for root in ["Vivaldi", "Google/Chrome", "Orion Next", "Deep/Er/Fork"] {
        root_with_state(&home, root);
    }
    fs::create_dir_all(home.join("Library/Application Support/Mozilla")).unwrap();
    // A folder that is not a browser (no profile in Local State) never gets a manifest.
    fs::create_dir_all(home.join("Library/Application Support/Cursor")).unwrap();
    fs::write(home.join("Library/Application Support/Cursor/Local State"), "{}").unwrap();
    // An existing file in a hosts folder is left alone.
    let hosts = home.join("Library/Application Support/Orion Next/NativeMessagingHosts");
    fs::create_dir_all(&hosts).unwrap();
    fs::write(hosts.join("other.json"), "keep me").unwrap();

    let host = host_binary_path(&home);
    let summary = repair_manifests(&home, &host, NOW).unwrap();
    for root in ["Vivaldi", "Google/Chrome", "Orion Next", "Deep/Er/Fork", "Mozilla"] {
        let raw = fs::read(manifest_at(&home, root)).unwrap_or_else(|_| panic!("missing manifest for {root}"));
        let json: serde_json::Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(json["path"], host.to_str().unwrap());
    }
    assert!(summary.contains("Orion Next"), "an unlisted browser is named by its folder: {summary}");
    assert!(!manifest_at(&home, "Cursor").exists(), "Electron app folders get nothing");
    assert_eq!(fs::read_to_string(hosts.join("other.json")).unwrap(), "keep me");
    let before = fs::read(manifest_at(&home, "Orion Next")).unwrap();
    let again = repair_manifests(&home, &host, NOW + 1).unwrap();
    assert!(again.to_lowercase().contains("already"), "{again}");
    assert_eq!(fs::read(manifest_at(&home, "Orion Next")).unwrap(), before);

    // The running guard rescans once for each new unprotected pid and never twice within 30 s.
    let apps = home.join("Applications");
    let vivaldi = make_app(&apps, "Vivaldi.app", "com.vivaldi.Vivaldi", WEB_SCHEMES);
    let fork_app = make_app(&apps, "Fork.app", "org.example.fork", WEB_SCHEMES);
    add_chromium_engine(&fork_app, "Fork Framework.framework", "Fork Helper.app");
    let seen_at = |pid: i32, id: &str, path: &Path| SeenApp {
        app: RunningApp { pid, bundle: Some(id.into()), executable: None, launched_ms: Some(1) },
        bundle_path: Some(path.to_string_lossy().to_string()),
        regular: true,
    };
    let mut system = SeenSystem::with(vec![seen_at(100, "com.vivaldi.Vivaldi", &vivaldi)]);
    let config = GuardConfig { heartbeat_dir: support.join("hb"), events_path: support.join("events.json"), support_dir: support.clone() };
    let mut sink = Vec::new();
    let mut runtime = GuardRuntime::start(config, NOW, &mut sink).with_home(home.clone(), host.clone());
    let target = manifest_at(&home, "Vivaldi");
    fs::remove_file(&target).unwrap();
    runtime.run(&mut system, false, NOW, true, &mut sink);
    assert!(!target.exists(), "a dry run writes nothing");
    runtime.run(&mut system, false, NOW, false, &mut sink);
    assert!(target.exists(), "an unprotected browser triggers a rescan that rewrites the manifest");
    fs::remove_file(&target).unwrap();
    runtime.run(&mut system, false, NOW + 1_000, false, &mut sink);
    assert!(!target.exists(), "the same pid never triggers a second rescan");
    system.0.borrow_mut().push(seen_at(101, "org.example.fork", &fork_app));
    runtime.run(&mut system, false, NOW + 5_000, false, &mut sink);
    assert!(!target.exists(), "a new pid inside 30 s waits for the window");
    runtime.run(&mut system, false, NOW + 31_000, false, &mut sink);
    assert!(target.exists(), "the waiting pid triggers the next rescan after 30 s");
    fs::remove_dir_all(home).unwrap();
    fs::remove_dir_all(support).unwrap();
}

#[test]
fn browser_status_names_unlisted_browsers_by_their_app_name() {
    let (home, support) = (temp("names-home"), temp("names-support"));
    let apps = home.join("Applications");
    let engine = |app: &Path| add_chromium_engine(app, "Codex Framework.framework", "Codex Helper.app");
    let shown = make_app(&apps, "ChatGPT.app", "com.openai.codex", &format!("<key>CFBundleDisplayName</key><string>ChatGPT</string><key>CFBundleName</key><string>Codex</string>{WEB_SCHEMES}"));
    let named = make_app(&apps, "Plain Name.app", "com.example.second", &format!("<key>CFBundleName</key><string>Second Browser</string>{WEB_SCHEMES}"));
    let filed = make_app(&apps, "Third One.app", "com.example.third", WEB_SCHEMES);
    for app in [&shown, &named, &filed] {
        engine(app);
    }
    let seen_at = |pid: i32, id: &str, path: &Path| SeenApp {
        app: RunningApp { pid, bundle: Some(id.into()), executable: None, launched_ms: Some(1) },
        bundle_path: Some(path.to_string_lossy().to_string()),
        regular: true,
    };
    let system = SeenSystem::with(vec![
        seen_at(1, "com.openai.codex", &shown),
        seen_at(2, "com.example.second", &named),
        seen_at(3, "com.example.third", &filed),
    ]);
    let run = |flags: &[(&str, &str)]| {
        let args = CliArgs {
            command: "browser-status".into(),
            subcommand: None,
            flags: flags.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect(),
            positional: Vec::new(),
        };
        let mut out = Vec::new();
        run_with(&args, &mut out, &support, &system, NOW).unwrap();
        String::from_utf8(out).unwrap()
    };
    let text = run(&[]);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(text.contains("ChatGPT") && text.contains("Second Browser") && text.contains("Third One"), "{text}");
    assert!(!text.contains("com.openai") && !text.contains("com.example") && !text.contains("Codex"), "never a bundle id: {text}");
    assert!(!text.contains('\u{2014}') && !text.contains('\u{2013}'));
    let json: Vec<BrowserStatusEntry> = serde_json::from_str(&run(&[("json", "")])).unwrap();
    let ids: Vec<(&str, &str)> = json.iter().map(|item| (item.bundle_id.as_str(), item.name.as_str())).collect();
    assert!(ids.contains(&("com.openai.codex", "ChatGPT")), "--json keeps the bundle id field: {ids:?}");
    assert!(ids.contains(&("com.example.third", "Third One")), "{ids:?}");
    fs::remove_dir_all(home).unwrap();
    fs::remove_dir_all(support).unwrap();
}

/// A warned browser that gets protected before its close saves one thank-you event and stays open.
#[test]
fn a_browser_protected_during_its_countdown_saves_a_thank_you_and_stays_open() {
    use super::guard_fakes::{beat, config, old_app, temp, FakeApps, VIVALDI};
    use leko_core::enforcement::browser_guard::{events_after, write_heartbeat, GuardEventKind as Kind, HeartbeatRecord};
    for (private, warning, thanks) in [(false, Kind::Warning, Kind::Restored), (true, Kind::WarningPrivate, Kind::RestoredPrivate)] {
        let dir = temp(if private { "thanks-private" } else { "thanks-plain" });
        let fake = FakeApps::with(vec![old_app(7, VIVALDI)]);
        let mut system = fake.clone();
        let mut runtime = GuardRuntime::start(config(&dir), NOW, &mut std::io::sink());
        for second in 1..=70 {
            let now = NOW + second * 1000;
            if private || second >= 40 {
                write_heartbeat(&config(&dir).heartbeat_dir, &HeartbeatRecord { incognito_allowed: second >= 40, ..beat(VIVALDI, now) }).unwrap();
            }
            runtime.run(&mut system, true, now, false, &mut std::io::sink());
        }
        let events = events_after(&config(&dir).events_path, 0);
        let kinds: Vec<(Kind, i64, &str)> = events.iter().map(|e| (e.kind, e.seconds_left, e.name.as_str())).collect();
        assert_eq!(kinds, vec![(warning, 30, "Vivaldi"), (thanks, 0, "Vivaldi")]);
        assert!(fake.0.borrow().asked.is_empty(), "the browser stays open");
        fs::remove_dir_all(dir).unwrap();
    }
}
