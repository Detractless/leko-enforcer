//! Native messaging host manifests for every installed supported browser. Each points at
//! ~/bin/leko-nmh and allows only the pinned Leko extension. Repair is idempotent: a manifest that
//! already has the right bytes is left alone, and a corrupt one is set aside, never overwritten.

use std::fs;
use std::path::{Path, PathBuf};

use super::browser_catalog::{HostManifestKind, KnownBrowser};
use super::browser_discovery::data_root_scan::{find_manifest_roots, ManifestRoot};
use super::guard_files::{set_aside_corrupt, write_bytes_atomic};
use super::guard_speech::repair_line;
use super::heartbeat_file::{pinned_origin, HOST_NAME, PINNED_GECKO_ID};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepairOutcome {
    Written,
    Unchanged,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairResult {
    pub browser_name: String,
    pub path: PathBuf,
    pub outcome: RepairOutcome,
}

/// Where `leko agent install` links the host binary.
pub fn host_binary_path(home: &Path) -> PathBuf {
    home.join("bin/leko-nmh")
}

/// The manifest file for a browser under `home`, or None when Leko has no extension for it.
pub fn manifest_path(home: &Path, browser: &KnownBrowser) -> Option<PathBuf> {
    match browser.manifest_kind {
        HostManifestKind::Unsupported => None,
        _ => Some(home.join(browser.manifest_dir).join(format!("{HOST_NAME}.json"))),
    }
}

/// The exact manifest bytes for a browser, or None when Leko has no extension for it.
pub fn manifest_json(browser: &KnownBrowser, host_path: &Path) -> Option<String> {
    manifest_text(browser.manifest_kind, host_path)
}

/// The exact manifest bytes for a kind of browser, or None for an unsupported one.
pub fn manifest_text(kind: HostManifestKind, host_path: &Path) -> Option<String> {
    let path = host_path.to_string_lossy().to_string();
    let value = match kind {
        HostManifestKind::Unsupported => return None,
        HostManifestKind::Chromium => serde_json::json!({
            "name": HOST_NAME,
            "description": "Leko browser protection heartbeat host",
            "path": path,
            "type": "stdio",
            "allowed_origins": [pinned_origin()],
        }),
        HostManifestKind::Mozilla => serde_json::json!({
            "name": HOST_NAME,
            "description": "Leko browser protection heartbeat host",
            "path": path,
            "type": "stdio",
            "allowed_extensions": [PINNED_GECKO_ID],
        }),
    };
    serde_json::to_string_pretty(&value).ok().map(|text| text + "\n")
}

/// True when the browser has been used on this Mac (its data folder exists under `home`).
pub fn is_installed(home: &Path, browser: &KnownBrowser) -> bool {
    !browser.data_root.is_empty() && home.join(browser.data_root).is_dir()
}

/// Write the host manifest into `NativeMessagingHosts` of every root: the known installed
/// browsers' folders and every Chromium data root the scan finds. Other files there are never
/// touched; a manifest with the right bytes is left alone; a corrupt one is set aside first.
pub fn repair_host_manifests(home: &Path, host_path: &Path, now_ms: i64) -> std::io::Result<Vec<RepairResult>> {
    repair_in_roots(&find_manifest_roots(home).roots, host_path, now_ms)
}

/// Write the manifest into each root's `NativeMessagingHosts` folder (created when missing).
pub fn repair_in_roots(roots: &[ManifestRoot], host_path: &Path, now_ms: i64) -> std::io::Result<Vec<RepairResult>> {
    let mut results: Vec<RepairResult> = Vec::new();
    for root in roots {
        let Some(text) = manifest_text(root.kind, host_path) else { continue };
        let path = root.dir.join("NativeMessagingHosts").join(format!("{HOST_NAME}.json"));
        if results.iter().any(|done| done.path == path) {
            continue;
        }
        let outcome = match fs::read(&path) {
            Ok(existing) if existing == text.as_bytes() => RepairOutcome::Unchanged,
            Ok(existing) => {
                if serde_json::from_slice::<serde_json::Value>(&existing).is_err() {
                    set_aside_corrupt(&path, now_ms)?;
                }
                write_bytes_atomic(&path, text.as_bytes())?;
                RepairOutcome::Written
            }
            Err(_) => {
                write_bytes_atomic(&path, text.as_bytes())?;
                RepairOutcome::Written
            }
        };
        results.push(RepairResult { browser_name: root.name.clone(), path, outcome });
    }
    Ok(results)
}

/// One plain sentence or two saying what a repair did.
pub fn repair_summary(results: &[RepairResult]) -> String {
    let names = |wanted: RepairOutcome| -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for result in results.iter().filter(|result| result.outcome == wanted) {
            if !names.contains(&result.browser_name) {
                names.push(result.browser_name.clone());
            }
        }
        names
    };
    repair_line(&names(RepairOutcome::Written), &names(RepairOutcome::Unchanged))
}
