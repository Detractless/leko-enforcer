//! Browser discovery on fixtures only: the pure classifier, running browser detection over a fake
//! app list, and the data-root scanner on a temp Application Support. Nothing touches real apps.

use std::cell::Cell;
use std::fs;
use std::path::Path;

use super::guard_fakes::*;
use leko_cli::browser_guard::browser_discovery::BrowserDiscovery;
use leko_cli::browser_guard::running_browsers::{AppSystem, SeenApp};
use leko_core::enforcement::browser_guard::{classify, find_manifest_roots, scan_chromium_roots, AppFacts, BrowserVerdict, HostManifestKind};
use leko_platform_macos::browser_host::bundle_facts::read_bundle_facts;

fn facts(id: &str, path: &str) -> AppFacts {
    AppFacts { bundle_id: id.into(), app_path: path.into(), ..AppFacts::default() }
}

fn web(mut base: AppFacts) -> AppFacts {
    base.url_schemes = vec!["http".into(), "https".into()];
    base
}

fn with_frameworks(mut base: AppFacts, frameworks: &[&str], helpers: &[&str]) -> AppFacts {
    base.framework_names = frameworks.iter().map(|name| name.to_string()).collect();
    base.helper_apps = helpers.iter().map(|name| name.to_string()).collect();
    base
}

fn gecko(mut base: AppFacts) -> AppFacts {
    base.has_xul = true;
    base.has_omni_ja = true;
    base
}

fn menu_bar(mut base: AppFacts) -> AppFacts {
    base.ls_ui_element = true;
    base
}

fn verdict(base: &AppFacts) -> Option<String> {
    match classify(base) {
        BrowserVerdict::Browser { name, .. } => Some(name),
        BrowserVerdict::NotBrowser { .. } => None,
    }
}

#[test]
fn the_browser_classifier_finds_real_browsers_and_skips_desktop_and_system_apps() {
    // Real browsers: an unlisted Chromium fork, the ChatGPT.app shape, a Gecko fork, a WebKit browser.
    let vivaldi = with_frameworks(
        web(facts("com.vivaldi.Vivaldi", "/Applications/Vivaldi.app")),
        &["Vivaldi Framework.framework", "Sparkle.framework"],
        &["Vivaldi Helper.app", "Vivaldi Helper (Renderer).app"],
    );
    assert_eq!(verdict(&vivaldi).as_deref(), Some("Vivaldi"));
    let fork = with_frameworks(facts("org.example.fork", "/Applications/Fork.app"), &["Fork Framework.framework"], &["Fork Helper.app"]);
    assert_eq!(verdict(&fork).as_deref(), Some("Fork"), "a Chromium fork counts even before it registers its schemes");
    let mut chatgpt = with_frameworks(
        web(facts("com.openai.codex", "/Applications/ChatGPT.app")),
        &["Codex Framework.framework"],
        &["Codex (Renderer).app", "Codex Helper.app"],
    );
    chatgpt.display_name = Some("ChatGPT".into());
    chatgpt.bundle_name = Some("Codex".into());
    assert_eq!(verdict(&chatgpt).as_deref(), Some("ChatGPT"));
    chatgpt.display_name = None;
    assert_eq!(verdict(&chatgpt).as_deref(), Some("Codex"), "CFBundleName comes second");
    chatgpt.bundle_name = None;
    assert_eq!(verdict(&chatgpt).as_deref(), Some("ChatGPT"), "the .app file name comes last, never the bundle id");
    chatgpt.app_path = "/Applications/com.openai.codex.app".into();
    assert_eq!(verdict(&chatgpt).as_deref(), Some("a browser"), "an id is never used as a name");
    assert_eq!(verdict(&gecko(web(facts("org.example.fox", "/Applications/Fox.app")))).as_deref(), Some("Fox"));
    assert!(verdict(&web(facts("com.example.orionish", "/Applications/Orionish.app"))).is_some());
    for seeded in ["com.google.Chrome", "org.mozilla.firefox", "com.apple.Safari", "com.brave.Browser"] {
        assert!(verdict(&facts(seeded, "/Applications/Seed.app")).is_some(), "{seeded} is on the seed list");
    }
    assert!(verdict(&facts("com.apple.Safari", "/Applications/Safari.app")).is_some());

    // Desktop apps built on Electron, CEF or nwjs never count, even when they register http and https.
    let electron = &["Electron Framework.framework", "Mantle.framework"];
    let helpers = &["Code Helper.app", "Code Helper (Renderer).app"];
    let desktop = [
        with_frameworks(web(facts("com.microsoft.VSCode", "/Applications/Visual Studio Code.app")), electron, helpers),
        with_frameworks(web(facts("com.hnc.Discord", "/Applications/Discord.app")), electron, helpers),
        with_frameworks(web(facts("com.tinyspeck.slackmacgap", "/Applications/Slack.app")), electron, helpers),
        with_frameworks(
            web(facts("com.spotify.client", "/Applications/Spotify.app")),
            &["Chromium Embedded Framework.framework"],
            &["Spotify Helper.app", "Spotify Helper (Renderer).app"],
        ),
        with_frameworks(web(facts("com.example.cef", "/Applications/CefApp.app")), &["Chromium Embedded Framework.framework"], &[]),
        with_frameworks(web(facts("io.nwjs.app", "/Applications/Nw.app")), &["nwjs Framework.framework"], &["nwjs Helper.app"]),
    ];
    for app in &desktop {
        assert_eq!(verdict(app), None, "{} is a desktop app", app.bundle_id);
    }

    // Menu bar and background helpers, macOS, Leko and Gecko mail or reference apps never count.
    let mut agent = web(facts("com.example.agent", "/Applications/Agent.app"));
    agent.ls_background_only = true;
    let skipped = [
        menu_bar(web(facts("com.sindresorhus.Velja", "/Applications/Velja.app"))),
        menu_bar(web(facts("net.kassett.Finicky", "/Applications/Finicky.app"))),
        menu_bar(web(facts("com.choosyosx.Choosy", "/Applications/Choosy.app"))),
        agent,
        web(facts("com.apple.Terminal", "/Applications/Utilities/Terminal.app")),
        with_frameworks(web(facts("org.example.sysapp", "/System/Applications/Thing.app")), &["X Framework.framework"], &["X Helper.app"]),
        web(facts("com.leko.pill", "/Applications/Leko Pill.app")),
        gecko(facts("org.mozilla.thunderbird", "/Applications/Thunderbird.app")),
        gecko(facts("org.zotero.zotero", "/Applications/Zotero.app")),
        facts("com.example.notes", "/Applications/Notes Plus.app"),
        facts("", "/Applications/Nothing.app"),
    ];
    for app in &skipped {
        match classify(app) {
            BrowserVerdict::NotBrowser { why } => assert!(!why.is_empty(), "{} has a reason", app.bundle_id),
            other => panic!("{} was flagged as a browser: {other:?}", app.bundle_id),
        }
    }
}

fn seen(pid: i32, id: &str, path: &Path, regular: bool) -> SeenApp {
    SeenApp { app: app(pid, Some(id)), bundle_path: Some(path.to_string_lossy().to_string()), regular }
}

#[test]
fn running_browsers_include_unlisted_regular_apps_and_never_background_ones() {
    let root = temp("discovery-apps");
    let chatgpt = make_app(&root, "Applications/ChatGPT.app", "com.openai.codex", &format!("<key>CFBundleDisplayName</key><string>ChatGPT</string>{WEB_SCHEMES}"));
    add_chromium_engine(&chatgpt, "Codex Framework.framework", "Codex (Renderer).app");
    let helper = chatgpt.join("Contents/Frameworks/Codex Helper.app");
    fs::create_dir_all(helper.join("Contents")).unwrap();
    fs::write(helper.join("Contents/Info.plist"), "<plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>com.openai.codex.helper</string></dict></plist>").unwrap();
    let code = make_app(&root, "Applications/Code.app", "com.microsoft.VSCode", WEB_SCHEMES);
    fs::create_dir_all(code.join("Contents/Frameworks/Electron Framework.framework")).unwrap();
    let velja = make_app(&root, "Applications/Velja.app", "com.sindresorhus.Velja", &format!("<key>LSUIElement</key><true/>{WEB_SCHEMES}"));
    let vivaldi_a = make_app(&root, "Applications/Vivaldi.app", "com.vivaldi.Vivaldi", WEB_SCHEMES);
    let vivaldi_b = make_app(&root, "Home/Applications/Vivaldi.app", "com.vivaldi.Vivaldi", WEB_SCHEMES);
    let broken = root.join("Applications/Broken.app");
    fs::create_dir_all(broken.join("Contents")).unwrap();

    let apps = vec![
        seen(10, "com.openai.codex", &chatgpt, true),
        seen(11, "com.openai.codex.helper", &helper, true),
        seen(12, "com.microsoft.VSCode", &code, true),
        seen(13, "com.sindresorhus.Velja", &velja, true),
        seen(14, "com.vivaldi.Vivaldi", &vivaldi_a, true),
        seen(15, "com.vivaldi.Vivaldi", &vivaldi_b, true),
        seen(16, "com.vivaldi.Vivaldi.helper", &vivaldi_a, false),
        seen(17, "com.example.Broken", &broken, true),
        seen(18, "com.google.Chrome", &root.join("Applications/Chrome.app"), true),
        SeenApp { app: app(19, Some("com.apple.Safari")), bundle_path: None, regular: true },
        app_without_path(20, "com.openai.codex.other"),
    ];
    let reads = Cell::new(0);
    let reader = |path: &Path| {
        reads.set(reads.get() + 1);
        read_bundle_facts(path)
    };
    let mut discovery = BrowserDiscovery::default();
    let found = discovery.find(&apps, 1, &reader);
    let list: Vec<(&str, &str, i32)> = found.iter().map(|item| (item.bundle_id.as_str(), item.name.as_str(), item.pid)).collect();
    assert_eq!(
        list,
        vec![
            ("com.apple.Safari", "Safari", 19),
            ("com.google.Chrome", "Chrome", 18),
            ("com.vivaldi.Vivaldi", "Vivaldi", 14),
            ("com.openai.codex", "ChatGPT", 10),
        ],
        "seeded browsers first, then unlisted ones; helpers, Electron, menu bar and broken apps are left out"
    );
    let first_reads = reads.get();
    assert!(first_reads <= 4, "each app folder is read at most once: {first_reads}");
    assert_eq!(discovery.find(&apps, 1, &reader).len(), 4);
    assert_eq!(reads.get(), first_reads, "a second look reads nothing again");

    // A headless Vivaldi (no regular app entry) and a background copy of a fork are never counted.
    let headless = vec![seen(30, "com.vivaldi.Vivaldi", &vivaldi_a, false), seen(31, "com.openai.codex", &chatgpt, false)];
    assert!(BrowserDiscovery::default().find(&headless, 1, &reader).is_empty());
    // Leko's own processes and the enforcer's pid are never browsers.
    let own = vec![seen(40, "com.openai.codex", &chatgpt, true)];
    assert!(BrowserDiscovery::default().find(&own, 40, &reader).is_empty());

    // The default AppSystem (no folders known) still finds the seeded browsers and nothing else.
    let plain = SeenSystem::with(vec![seen(50, "com.vivaldi.Vivaldi", &vivaldi_a, true)]);
    assert_eq!(BrowserDiscovery::default().find(&plain.running_apps().unwrap(), 1, &reader).len(), 1);
    assert_eq!(FakeApps::with(vec![old_app(5, VIVALDI)]).running_apps().unwrap()[0].regular, true);
    fs::remove_dir_all(root).unwrap();
}

fn app_without_path(pid: i32, id: &str) -> SeenApp {
    SeenApp { app: app(pid, Some(id)), bundle_path: None, regular: true }
}

fn make_root(support: &Path, relative: &str, local_state: &str, with_default: bool) {
    let dir = support.join(relative);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("Local State"), local_state).unwrap();
    if with_default {
        fs::create_dir_all(dir.join("Default")).unwrap();
    }
}

const PROFILE_STATE: &str = r#"{"profile":{"info_cache":{}}}"#;

#[test]
fn chromium_data_roots_are_found_at_depth_1_to_3_and_junk_is_skipped() {
    let home = temp("discovery-roots");
    let support = home.join("Library/Application Support");
    fs::create_dir_all(&support).unwrap();
    make_root(&support, "Vivaldi", PROFILE_STATE, true);
    make_root(&support, "Google/Chrome", PROFILE_STATE, true);
    make_root(&support, "Fork Browser", PROFILE_STATE, false);
    let profile_only = support.join("Orion Next");
    make_root(&support, "Orion Next", PROFILE_STATE, false);
    fs::create_dir_all(profile_only.join("Profile 2")).unwrap();
    make_root(&support, "One/Two/Three", PROFILE_STATE, true);
    make_root(&support, "One/Two/Three/Four", PROFILE_STATE, true);
    // Electron apps and junk: no profile object, no Default folder, not JSON, skipped names.
    make_root(&support, "Cursor", PROFILE_STATE, false);
    make_root(&support, "Claude", r#"{"os_crypt":{}}"#, true);
    make_root(&support, "Broken State", "{ not json", true);
    make_root(&support, "Profile String", r#"{"profile":"no"}"#, true);
    make_root(&support, "MobileSync/Backup", PROFILE_STATE, true);
    make_root(&support, "Steam/steamapps", PROFILE_STATE, true);
    make_root(&support, ".hidden/Root", PROFILE_STATE, true);
    make_root(&support, "scoped_dir1234", PROFILE_STATE, true);
    make_root(&support, "Caches/Root", PROFILE_STATE, true);
    // Symlinks are never followed, including a loop and a link to a real root elsewhere.
    let outside = home.join("elsewhere");
    make_root(&outside, "Real Root", PROFILE_STATE, true);
    std::os::unix::fs::symlink(outside.join("Real Root"), support.join("Linked Root")).unwrap();
    std::os::unix::fs::symlink(&support, support.join("One/loop")).unwrap();
    std::os::unix::fs::symlink(&support, support.join("Google/loop")).unwrap();

    let scan = scan_chromium_roots(&support);
    let found: Vec<String> = scan.roots.iter().map(|root| root.dir.strip_prefix(&support).unwrap().to_string_lossy().to_string()).collect();
    assert_eq!(found, vec!["Google/Chrome".to_string(), "One/Two/Three".into(), "Orion Next".into(), "Vivaldi".into()], "{found:?}");
    assert!(scan.roots.iter().all(|root| root.kind == HostManifestKind::Chromium));
    let names: Vec<&str> = scan.roots.iter().map(|root| root.name.as_str()).collect();
    assert_eq!(names, vec!["Chrome", "Three", "Orion Next", "Vivaldi"]);
    assert_eq!(scan.problems.len(), 1, "{:?}", scan.problems);
    assert!(scan.problems[0].contains("Broken State"), "the unreadable Local State is reported: {:?}", scan.problems);

    // An unreadable Local State (a folder, not a file) is reported and the scan continues.
    let odd = support.join("Odd Browser");
    fs::create_dir_all(odd.join("Local State")).unwrap();
    fs::create_dir_all(odd.join("Default")).unwrap();
    let again = scan_chromium_roots(&support);
    assert_eq!(again.roots.len(), 4, "one bad folder never stops the scan");
    assert!(again.problems.iter().any(|line| line.contains("Broken State")), "{:?}", again.problems);

    // Known paths are always kept: Firefox's Mozilla folder has no Local State at all.
    fs::create_dir_all(support.join("Mozilla")).unwrap();
    fs::create_dir_all(support.join("BraveSoftware/Brave-Browser")).unwrap();
    let all = find_manifest_roots(&home);
    let kinds: Vec<(&str, HostManifestKind)> = all.roots.iter().map(|root| (root.name.as_str(), root.kind)).collect();
    assert!(kinds.contains(&("Firefox", HostManifestKind::Mozilla)), "{kinds:?}");
    assert!(kinds.contains(&("Brave", HostManifestKind::Chromium)), "{kinds:?}");
    assert!(kinds.contains(&("Vivaldi", HostManifestKind::Chromium)) && kinds.contains(&("Chrome", HostManifestKind::Chromium)));
    assert_eq!(all.roots.iter().filter(|root| root.dir == support.join("Vivaldi")).count(), 1, "no root is listed twice");
    assert!(!all.roots.iter().any(|root| root.dir.ends_with("Cursor") || root.dir.ends_with("Claude")));
    fs::remove_dir_all(home).unwrap();
}
