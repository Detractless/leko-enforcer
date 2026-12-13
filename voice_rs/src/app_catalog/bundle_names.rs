//! What an app bundle calls itself: its display name, then its bundle name, then its file name.
//! A missing, empty or broken `Info.plist` never fails; the app is then named by its file.

use std::path::Path;

use crate::dialog::setup::plist_read::plist_string;

/// The names and bundle id read from one `.app` folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BundleNames {
    /// Display name, else bundle name, else file name.
    pub name: String,
    /// The file name without `.app`.
    pub file_name: String,
    /// Empty when the bundle has no readable id.
    pub bundle_id: String,
}

/// The names of the bundle at `app`.
pub fn read(app: &Path) -> BundleNames {
    let file_name = app
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.strip_suffix(".app").unwrap_or(n).to_string())
        .unwrap_or_default();
    let plist = app.join("Contents/Info.plist");
    let pick = |key: &str| plist_string(&plist, key).filter(|v| !v.trim().is_empty());
    let name = pick("CFBundleDisplayName").or_else(|| pick("CFBundleName")).unwrap_or_else(|| file_name.clone());
    BundleNames { name, file_name, bundle_id: pick("CFBundleIdentifier").unwrap_or_default() }
}
