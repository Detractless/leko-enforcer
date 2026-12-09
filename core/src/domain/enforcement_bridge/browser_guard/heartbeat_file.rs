//! One heartbeat file per browser, named by the browser's main bundle id. The native host is the
//! only writer; the enforcer, CLI and voice only read. Each write is atomic, so two browsers beating
//! at once never touch each other's file, and a reader never sees half a record.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::browser_catalog::fold_to_browser;
use super::guard_files::{read_json, write_json_atomic, JsonRead};

/// The pinned Chromium extension id (from the `key` in src/blocker-extension/manifest.json).
pub const PINNED_EXTENSION_ID: &str = "oaiakfeklaidbelpgifljbahpkchfpfo";
/// The pinned Firefox extension id (browser_specific_settings.gecko.id in the manifest).
pub const PINNED_GECKO_ID: &str = "leko-enforcer@detractless.local";
/// The native messaging host name the extension connects to.
pub const HOST_NAME: &str = "com.leko.enforcer";

/// The caller origin Chromium browsers pass to the host as its first argument.
pub fn pinned_origin() -> String {
    format!("chrome-extension://{PINNED_EXTENSION_ID}/")
}

/// True when `id` is the pinned Leko extension (Chromium id or Firefox gecko id).
pub fn is_pinned_extension(id: &str) -> bool {
    id == PINNED_EXTENSION_ID || id == PINNED_GECKO_ID
}

/// One recorded heartbeat. `bundle_id` comes from the host's parent process, never from the
/// message; `received_at_ms` is the host's clock; `sent_at_ms` is the extension's claim.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeartbeatRecord {
    pub bundle_id: String,
    pub extension_id: String,
    pub extension_version: String,
    pub incognito_allowed: bool,
    pub seq: u64,
    pub sent_at_ms: i64,
    pub received_at_ms: i64,
}

/// The heartbeat file for a browser's main bundle id inside the heartbeat folder.
pub fn heartbeat_file(dir: &Path, bundle_id: &str) -> PathBuf {
    let safe: String = bundle_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
        .collect();
    dir.join(format!("{safe}.json"))
}

/// True for an id safe to name a file after: letters, digits, dots and dashes, at most 155
/// characters, no "..", not starting with a dot.
pub fn is_valid_bundle_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 155
        && !id.starts_with('.')
        && !id.contains("..")
        && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

/// Save a heartbeat atomically under its browser's main bundle id (helpers of a listed browser
/// fold into its main app). Any other valid bundle id is stored as given; an invalid one is refused
/// and nothing is written.
pub fn write_heartbeat(dir: &Path, record: &HeartbeatRecord) -> std::io::Result<PathBuf> {
    let main_id = match fold_to_browser(&record.bundle_id) {
        Some(browser) => browser.bundle_id.to_string(),
        None if is_valid_bundle_id(&record.bundle_id) => record.bundle_id.clone(),
        None => {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "the browser's bundle id is not valid"));
        }
    };
    let mut stored = record.clone();
    stored.bundle_id = main_id.clone();
    let path = heartbeat_file(dir, &main_id);
    write_json_atomic(&path, &stored)?;
    Ok(path)
}

/// Read a browser's heartbeat file without changing it. Missing, empty and corrupt files are
/// reported as such; so is a file whose record names a different browser.
pub fn read_heartbeat(dir: &Path, bundle_id: &str) -> JsonRead<HeartbeatRecord> {
    match read_json::<HeartbeatRecord>(&heartbeat_file(dir, bundle_id)) {
        JsonRead::Ok(record) if record.bundle_id != bundle_id => {
            JsonRead::Bad(format!("heartbeat file for {bundle_id} names {}", record.bundle_id))
        }
        other => other,
    }
}
