//! Builds fake app folders in a temp dir: bundles with an `Info.plist`, a broken one, or none.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use leko_voice::app_catalog::scan::ScanRoot;
use leko_voice::app_catalog::{AppCatalog, InstalledApp};
use leko_voice::dialog::setup::running_apps::FixedRunning;

/// A bundle `<folder>/<file>.app` whose plist gives `id` and optionally a display name.
pub fn bundle(folder: &Path, file: &str, id: &str, display: Option<&str>) -> PathBuf {
    let app = folder.join(format!("{file}.app"));
    std::fs::create_dir_all(app.join("Contents")).unwrap();
    let shown = display.map(|d| format!("<key>CFBundleDisplayName</key><string>{d}</string>")).unwrap_or_default();
    let plist = format!("<plist><dict><key>CFBundleIdentifier</key><string>{id}</string>{shown}</dict></plist>");
    std::fs::write(app.join("Contents/Info.plist"), plist).unwrap();
    app
}

/// A bundle with the given raw text as its plist (or none).
pub fn raw_bundle(folder: &Path, file: &str, plist: Option<&str>) -> PathBuf {
    let app = folder.join(format!("{file}.app"));
    std::fs::create_dir_all(app.join("Contents")).unwrap();
    if let Some(text) = plist {
        std::fs::write(app.join("Contents/Info.plist"), text).unwrap();
    }
    app
}

pub fn root(path: &Path, depth: usize) -> ScanRoot {
    ScanRoot { path: path.to_path_buf(), depth }
}

pub fn catalog(roots: Vec<ScanRoot>, running: Vec<PathBuf>, cache: Option<PathBuf>) -> AppCatalog {
    AppCatalog::with_roots(roots, Arc::new(FixedRunning(running)), cache)
}

pub fn names(apps: &[InstalledApp]) -> Vec<String> {
    apps.iter().map(|a| a.name.clone()).collect()
}

/// A list of apps by name, for the matcher tests.
pub fn apps_named(list: &[&str]) -> Vec<InstalledApp> {
    list.iter()
        .map(|n| InstalledApp {
            name: n.to_string(),
            file_name: n.to_string(),
            bundle_id: format!("t.{n}"),
            path: PathBuf::from(format!("/Applications/{n}.app")),
            running: false,
        })
        .collect()
}
