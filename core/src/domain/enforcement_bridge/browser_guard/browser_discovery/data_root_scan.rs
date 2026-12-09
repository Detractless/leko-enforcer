//! Find the folders where browsers keep their profiles, so every one can get a native host
//! manifest. Chromium roots are found by walking Application Support at depth 1 to 3; the known
//! browsers' fixed paths (Firefox's Mozilla folder included) are always kept. std fs only; the
//! scan never follows a symlink and never writes.

use std::fs;
use std::path::{Path, PathBuf};

use super::super::browser_catalog::{HostManifestKind, KNOWN_BROWSERS};
use super::super::host_manifests::is_installed;

/// Big or irrelevant folders inside Application Support that are never entered.
pub const SKIP_SUPPORT: [&str; 12] = [
    "MobileSync", "Steam", "CloudDocs", "CallHistoryDB", "Knowledge", "FileProvider", "com.apple.TCC",
    "AddressBook", "Caches", "CrashReporter", "Dock", "iCloud",
];
const MAX_DEPTH: usize = 3;
const MAX_FOLDERS_VISITED: usize = 20_000;

/// One folder that can hold NativeMessagingHosts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestRoot {
    pub dir: PathBuf,
    pub kind: HostManifestKind,
    /// Plain name for text; never a bundle id.
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RootScan {
    pub roots: Vec<ManifestRoot>,
    /// One line per Local State that could not be read; the scan went on past each.
    pub problems: Vec<String>,
}

fn plain_folder_name(dir: &Path) -> String {
    let name = dir.file_name().and_then(|value| value.to_str()).unwrap_or("");
    if name.is_empty() || (name.contains('.') && !name.contains(' ')) || name == "User Data" {
        let parent = dir.parent().and_then(Path::file_name).and_then(|value| value.to_str()).unwrap_or("");
        if name == "User Data" && !parent.is_empty() && !parent.contains('.') {
            return parent.to_string();
        }
        return "another browser".to_string();
    }
    name.to_string()
}

fn accepts_root(dir: &Path, names: &[String], problems: &mut Vec<String>) -> bool {
    let state_path = dir.join("Local State");
    let text = match fs::read(&state_path) {
        Ok(bytes) => bytes,
        Err(error) => {
            problems.push(format!("{}: cannot read Local State ({error})", dir.display()));
            return false;
        }
    };
    let Ok(state) = serde_json::from_slice::<serde_json::Value>(&text) else {
        problems.push(format!("{}: Local State is not valid JSON", dir.display()));
        return false;
    };
    let has_profile_object = state.get("profile").is_some_and(|value| value.is_object());
    let has_profile_folder = names.iter().any(|name| name == "Default" || name.starts_with("Profile "));
    has_profile_object && has_profile_folder
}

/// Walk `support` (Application Support) and return every Chromium data root, plus problems.
pub fn scan_chromium_roots(support: &Path) -> RootScan {
    let mut scan = RootScan::default();
    let mut pending: Vec<(PathBuf, usize)> = vec![(support.to_path_buf(), 0)];
    let mut visited = 0usize;
    while let Some((dir, depth)) = pending.pop() {
        visited += 1;
        if visited > MAX_FOLDERS_VISITED {
            scan.problems.push("Application Support has too many folders; the scan stopped early".to_string());
            break;
        }
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        let mut names: Vec<String> = Vec::new();
        let mut folders: Vec<PathBuf> = Vec::new();
        let mut has_local_state = false;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                let skipped = name.starts_with('.') || name.starts_with("scoped_dir") || SKIP_SUPPORT.contains(&name.as_str());
                if !skipped {
                    folders.push(entry.path());
                }
            } else if name == "Local State" {
                has_local_state = true;
            }
            names.push(name);
        }
        if depth >= 1 && has_local_state {
            if accepts_root(&dir, &names, &mut scan.problems) {
                scan.roots.push(ManifestRoot { name: plain_folder_name(&dir), dir, kind: HostManifestKind::Chromium });
                continue;
            }
        }
        if depth < MAX_DEPTH {
            folders.sort();
            for folder in folders.into_iter().rev() {
                pending.push((folder, depth + 1));
            }
        }
    }
    scan.roots.sort_by(|a, b| a.dir.cmp(&b.dir));
    scan
}

/// Every folder that should hold the Leko host manifest under `home`: the known installed
/// browsers' fixed paths first (always kept), then every scanned Chromium root not already listed.
pub fn find_manifest_roots(home: &Path) -> RootScan {
    let mut scan = RootScan::default();
    for browser in KNOWN_BROWSERS.iter().filter(|browser| is_installed(home, browser)) {
        let dir = home.join(browser.data_root);
        if browser.manifest_kind != HostManifestKind::Unsupported && !scan.roots.iter().any(|root| root.dir == dir) {
            scan.roots.push(ManifestRoot { dir, kind: browser.manifest_kind, name: browser.name.to_string() });
        }
    }
    let found = scan_chromium_roots(&home.join("Library/Application Support"));
    scan.problems = found.problems;
    for root in found.roots {
        if !scan.roots.iter().any(|known| known.dir == root.dir) {
            scan.roots.push(root);
        }
    }
    scan
}
