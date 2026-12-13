//! flywheel-catalog-and-wording: agents, background-only bundles, helpers and system services
//! never enter the app catalog.

use std::path::Path;

use leko_voice::app_catalog::bundle_names::{is_real_app, path_allowed};

use crate::fixtures::{bundle, catalog, names, raw_bundle, root};

fn plist_with(extra: &str) -> String {
    format!("<plist><dict><key>CFBundleIdentifier</key><string>t.x</string>{extra}</dict></plist>")
}

/// AC-001: "agent and background-only bundles never enter the catalog"
#[test]
fn agent_and_background_only_bundles_never_enter_the_catalog() {
    let dir = tempfile::tempdir().unwrap();
    let apps = dir.path().join("Applications");
    std::fs::create_dir_all(&apps).unwrap();
    bundle(&apps, "Plain", "t.plain", None);
    raw_bundle(&apps, "Agent", Some(&plist_with("<key>LSUIElement</key><true/>")));
    raw_bundle(&apps, "Quiet", Some(&plist_with("<key>LSBackgroundOnly</key><true/>")));
    raw_bundle(&apps, "Stringy", Some(&plist_with("<key>LSUIElement</key><string>1</string>")));
    raw_bundle(&apps, "Visible", Some(&plist_with("<key>LSUIElement</key><false/>")));
    let running_agent = raw_bundle(&dir.path().join("elsewhere"), "Running Agent", Some(&plist_with("<key>LSUIElement</key><true/>")));
    let found = catalog(vec![root(&apps, 3)], vec![running_agent.clone()], None);
    found.refresh();
    assert_eq!(names(&found.apps()), ["Plain", "Visible"]);
    assert!(!is_real_app(&running_agent));
    let seeded = catalog(vec![], vec![running_agent], None);
    seeded.seed_from_running();
    assert!(seeded.apps().is_empty(), "a running agent must not seed the list");
    println!("agent and background-only bundles never enter the catalog: ok");
}

/// AC-002: "helpers and system service paths are never adopted as running apps"
#[test]
fn helpers_and_system_service_paths_are_never_adopted_as_running_apps() {
    let dir = tempfile::tempdir().unwrap();
    let apps = dir.path().join("Applications");
    std::fs::create_dir_all(&apps).unwrap();
    let main = bundle(&apps, "Host", "t.host", None);
    let helper = bundle(&main.join("Contents/Helpers"), "Host Helper", "t.helper", None);
    let framework = bundle(&dir.path().join("Library/Frameworks/Thing.framework/Versions"), "Thing Tool", "t.tool", None);
    let loose = bundle(&dir.path().join("elsewhere"), "Loose", "t.loose", None);
    let running = vec![main.clone(), helper.clone(), framework.clone(), loose.clone()];
    let found = catalog(vec![root(&apps, 3)], running.clone(), None);
    found.refresh();
    assert_eq!(names(&found.apps()), ["Host", "Loose"]);
    let seeded = catalog(vec![], running, None);
    seeded.seed_from_running();
    assert_eq!(names(&seeded.apps()), ["Host", "Loose"]);
    for service in ["/System/Library/CoreServices/Dock.app", "/System/Library/CoreServices/Finder.app", "/System/Library/PrivateFrameworks/X.framework/Y.app", "/Library/Apple/System/Library/CoreServices/Z.app"] {
        assert!(!path_allowed(Path::new(service)), "{service} is a system service");
    }
    assert!(path_allowed(Path::new("/Applications/Safari.app")));
    assert!(path_allowed(Path::new("/System/Applications/Notes.app")));
    println!("helpers and system service paths are never adopted as running apps: ok");
}
