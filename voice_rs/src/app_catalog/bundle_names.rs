//! What an app bundle calls itself: its display name, then its bundle name, then its file name.
//! A missing, empty or broken `Info.plist` never fails; the app is then named by its file.

use std::path::Path;

use crate::dialog::setup::plist_read::{plist_flag, plist_string};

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

/// Folders whose apps are system services, never apps a person blocks.
const SERVICE_PATHS: [&str; 3] = ["/System/Library/CoreServices", "/System/Library/PrivateFrameworks", "/Library/Apple"];

/// True when the bundle's `Info.plist` marks it an agent (`LSUIElement`) or background-only
/// (`LSBackgroundOnly`) app. A missing or broken plist is not background.
pub fn is_background(app: &Path) -> bool {
    let plist = app.join("Contents/Info.plist");
    plist_flag(&plist, "LSUIElement") || plist_flag(&plist, "LSBackgroundOnly")
}

/// False for a bundle inside another app (`X.app/Contents/...`), inside a `Frameworks` folder or
/// under a system service folder: those are helpers, never adopted as apps.
pub fn path_allowed(app: &Path) -> bool {
    if SERVICE_PATHS.iter().any(|folder| app.starts_with(folder)) {
        return false;
    }
    let parts: Vec<_> = app.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let last = parts.len().saturating_sub(1);
    let nested = parts.iter().take(last).enumerate().any(|(i, p)| p.ends_with(".app") && parts.get(i + 1).is_some_and(|n| n == "Contents"));
    !nested && !parts.iter().take(last).any(|p| p == "Frameworks")
}

/// True when `app` may enter the catalog: an allowed path and not a background bundle.
pub fn is_real_app(app: &Path) -> bool {
    path_allowed(app) && !is_background(app)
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
