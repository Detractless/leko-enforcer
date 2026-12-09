//! Bundle facts are read from fixture .app folders built in temp dirs: XML and binary plists,
//! framework and helper names, Gecko files, and bad bundles that must be skipped with a reason.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use leko_core::enforcement::browser_guard::{classify, BrowserVerdict};
use leko_platform_macos::browser_host::bundle_facts::read_bundle_facts;

fn plist_xml(id: &str, extra: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>CFBundleIdentifier</key><string>{id}</string>\n{extra}\n</dict></plist>\n"
    )
}

const WEB_SCHEMES: &str = "<key>CFBundleURLTypes</key><array><dict><key>CFBundleURLSchemes</key><array><string>http</string><string>HTTPS</string></array></dict></array>";

fn make_app(root: &Path, name: &str, plist: &str, binary: bool) -> PathBuf {
    let app = root.join(name);
    fs::create_dir_all(app.join("Contents")).unwrap();
    let file = app.join("Contents/Info.plist");
    fs::write(&file, plist).unwrap();
    if binary {
        let done = Command::new("plutil").args(["-convert", "binary1"]).arg(&file).status().unwrap();
        assert!(done.success());
        assert!(fs::read(&file).unwrap().starts_with(b"bplist"), "the fixture is a binary plist");
    }
    app
}

fn chromium_parts(app: &Path, framework: &str, helper: &str) {
    let helpers = app.join(format!("Contents/Frameworks/{framework}/Versions/1.0/Helpers"));
    fs::create_dir_all(helpers.join(helper)).unwrap();
    std::os::unix::fs::symlink("1.0", app.join(format!("Contents/Frameworks/{framework}/Versions/Current"))).unwrap();
}

#[test]
fn bundle_facts_come_from_info_plist_and_frameworks_and_bad_bundles_are_skipped() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();

    // An unlisted Chromium fork shaped like ChatGPT.app, with a binary plist.
    let extra = format!("<key>CFBundleDisplayName</key><string>ChatGPT</string><key>CFBundleName</key><string>Codex</string>{WEB_SCHEMES}");
    let chatgpt = make_app(dir, "ChatGPT.app", &plist_xml("com.openai.codex", &extra), true);
    chromium_parts(&chatgpt, "Codex Framework.framework", "Codex (Renderer).app");
    let facts = read_bundle_facts(&chatgpt).unwrap();
    assert_eq!(facts.bundle_id, "com.openai.codex");
    assert_eq!(facts.display_name.as_deref(), Some("ChatGPT"));
    assert_eq!(facts.bundle_name.as_deref(), Some("Codex"));
    assert_eq!(facts.url_schemes, vec!["http".to_string(), "https".to_string()]);
    assert_eq!(facts.framework_names, vec!["Codex Framework.framework".to_string()]);
    assert_eq!(facts.helper_apps, vec!["Codex (Renderer).app".to_string()], "Current is not counted twice");
    assert!(!facts.ls_ui_element && !facts.has_xul);
    assert!(matches!(classify(&facts), BrowserVerdict::Browser { ref name, .. } if name == "ChatGPT"));

    // The same app as XML gives the same facts.
    let xml_copy = make_app(dir, "ChatGPT Copy.app", &plist_xml("com.openai.codex", &extra), false);
    chromium_parts(&xml_copy, "Codex Framework.framework", "Codex (Renderer).app");
    let again = read_bundle_facts(&xml_copy).unwrap();
    assert_eq!((again.url_schemes.clone(), again.helper_apps.clone()), (facts.url_schemes.clone(), facts.helper_apps.clone()));

    // A menu bar app (binary plist, LSUIElement as a bool) and one with the flag as a string.
    let menu = make_app(dir, "Velja.app", &plist_xml("com.sindresorhus.Velja", &format!("<key>LSUIElement</key><true/>{WEB_SCHEMES}")), true);
    let menu_facts = read_bundle_facts(&menu).unwrap();
    assert!(menu_facts.ls_ui_element);
    assert!(!classify(&menu_facts).is_browser());
    let text_flag = make_app(dir, "Finicky.app", &plist_xml("net.kassett.Finicky", "<key>LSUIElement</key><string>1</string>"), false);
    assert!(read_bundle_facts(&text_flag).unwrap().ls_ui_element);
    let background = make_app(dir, "Agent.app", &plist_xml("com.example.agent", "<key>LSBackgroundOnly</key><true/>"), true);
    assert!(read_bundle_facts(&background).unwrap().ls_background_only);

    // Electron: the framework name decides, whatever the schemes say.
    let electron = make_app(dir, "Code.app", &plist_xml("com.microsoft.VSCode", WEB_SCHEMES), true);
    fs::create_dir_all(electron.join("Contents/Frameworks/Electron Framework.framework/Versions/A/Helpers")).unwrap();
    fs::create_dir_all(electron.join("Contents/Frameworks/Code Helper (Renderer).app")).unwrap();
    let electron_facts = read_bundle_facts(&electron).unwrap();
    assert!(electron_facts.helper_apps.contains(&"Code Helper (Renderer).app".to_string()));
    assert!(!classify(&electron_facts).is_browser());

    // A Gecko app: XUL plus omni.ja, with and without http and https.
    let gecko = make_app(dir, "Fox.app", &plist_xml("org.example.fox", WEB_SCHEMES), true);
    fs::create_dir_all(gecko.join("Contents/MacOS")).unwrap();
    fs::create_dir_all(gecko.join("Contents/Resources")).unwrap();
    fs::write(gecko.join("Contents/MacOS/XUL"), "x").unwrap();
    fs::write(gecko.join("Contents/Resources/omni.ja"), "x").unwrap();
    let gecko_facts = read_bundle_facts(&gecko).unwrap();
    assert!(gecko_facts.has_xul && gecko_facts.has_omni_ja);
    assert!(classify(&gecko_facts).is_browser());
    let mail = make_app(dir, "Mail Fox.app", &plist_xml("org.mozilla.thunderbird", "<key>CFBundleName</key><string>Thunderbird</string>"), false);
    fs::create_dir_all(mail.join("Contents/MacOS")).unwrap();
    fs::create_dir_all(mail.join("Contents/Resources")).unwrap();
    fs::write(mail.join("Contents/MacOS/XUL"), "x").unwrap();
    fs::write(mail.join("Contents/Resources/omni.ja"), "x").unwrap();
    assert!(!classify(&read_bundle_facts(&mail).unwrap()).is_browser());

    // Bad bundles: no Info.plist, an empty one, garbage, a non-dictionary plist, no bundle id.
    let none = dir.join("None.app");
    fs::create_dir_all(none.join("Contents")).unwrap();
    let empty = make_app(dir, "Empty.app", "", false);
    let garbage = make_app(dir, "Garbage.app", "this is { not a plist", false);
    let truncated = make_app(dir, "Truncated.app", "bplist00\u{1}\u{2}", false);
    let array_plist = make_app(dir, "Array.app", "<?xml version=\"1.0\"?><plist version=\"1.0\"><array><string>x</string></array></plist>", false);
    let no_id = make_app(dir, "NoId.app", "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleName</key><string>X</string></dict></plist>", false);
    let missing_app = dir.join("Missing.app");
    for bad in [none, empty, garbage, truncated, array_plist, no_id, missing_app] {
        let error = read_bundle_facts(&bad).expect_err(&format!("{} must be skipped", bad.display()));
        assert!(error.contains(bad.to_str().unwrap()), "the reason names the app: {error}");
    }

    // Wrong value types never crash the reader.
    let odd = make_app(
        dir,
        "Odd.app",
        &plist_xml("com.example.odd", "<key>CFBundleName</key><integer>5</integer><key>CFBundleURLTypes</key><string>no</string><key>LSUIElement</key><array/>"),
        true,
    );
    let odd_facts = read_bundle_facts(&odd).unwrap();
    assert!(odd_facts.bundle_name.is_none() && odd_facts.url_schemes.is_empty() && !odd_facts.ls_ui_element);
    assert_eq!(odd_facts.app_name(), "Odd");
}
