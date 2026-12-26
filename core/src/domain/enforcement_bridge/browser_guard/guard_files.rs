//! Atomic JSON files the browser guard shares between processes. Writes go to a unique temp file,
//! are synced, then renamed over the target, so a reader sees the old file or the new one, never a
//! half-written one. Readers never write: a bad file reads as `JsonRead::Bad`.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::de::DeserializeOwned;
use serde::Serialize;

pub const HEARTBEAT_DIR: &str = "browser-heartbeats";
pub const STATUS_FILE: &str = "browser-guard-status.json";
pub const EVENTS_FILE: &str = "browser-guard-events.json";
pub const COUNTDOWN_FILE: &str = "browser-guard-countdowns.json";

/// The heartbeat folder inside a Leko support folder.
pub fn heartbeat_dir(support_dir: &Path) -> PathBuf {
    support_dir.join(HEARTBEAT_DIR)
}

/// The guard status file the enforcer rewrites every tick; CLI and voice read it.
pub fn status_path(support_dir: &Path) -> PathBuf {
    support_dir.join(STATUS_FILE)
}

/// The guard event file voice polls for warnings and close notices.
pub fn events_path(support_dir: &Path) -> PathBuf {
    support_dir.join(EVENTS_FILE)
}

/// The countdown state file the enforcer resumes from after a restart.
pub fn countdown_path(support_dir: &Path) -> PathBuf {
    support_dir.join(COUNTDOWN_FILE)
}

/// What reading a JSON file found.
#[derive(Clone, Debug, PartialEq)]
pub enum JsonRead<T> {
    Missing,
    /// Empty, half-written or not the expected shape; the reason is for logs, never spoken.
    Bad(String),
    Ok(T),
}

impl<T> JsonRead<T> {
    pub fn ok(self) -> Option<T> {
        match self {
            JsonRead::Ok(value) => Some(value),
            _ => None,
        }
    }
}

/// Read and parse a JSON file without ever changing it.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> JsonRead<T> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return JsonRead::Missing,
        Err(error) => return JsonRead::Bad(format!("cannot read {}: {error}", path.display())),
    };
    if bytes.iter().all(|byte| byte.is_ascii_whitespace()) {
        return JsonRead::Bad(format!("{} is empty", path.display()));
    }
    match serde_json::from_slice(&bytes) {
        Ok(value) => JsonRead::Ok(value),
        Err(error) => JsonRead::Bad(format!("{} is corrupt: {error}", path.display())),
    }
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn unique_temp(path: &Path) -> std::io::Result<PathBuf> {
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "path has no file name"))?;
    let count = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    Ok(path.with_file_name(format!(".{name}.{}.{count}.tmp", std::process::id())))
}

/// Write `value` as JSON to `path` atomically, creating the parent folder if needed.
pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    let bytes = serde_json::to_vec_pretty(value).map_err(std::io::Error::other)?;
    write_bytes_atomic(path, &bytes)
}

/// Write raw bytes to `path` atomically, creating the parent folder if needed.
pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = unique_temp(path)?;
    let written = (|| {
        let mut file = File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temp, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temp);
        return written;
    }
    if let Some(parent) = path.parent() {
        if let Ok(directory) = File::open(parent) {
            let _ = directory.sync_all();
        }
    }
    Ok(())
}

/// Move a corrupt file aside (to `<name>.corrupt-<ms>`) so a fresh one can be written without
/// overwriting what was there. Returns the new path.
pub fn set_aside_corrupt(path: &Path, now_ms: i64) -> std::io::Result<PathBuf> {
    let name = path.file_name().and_then(|value| value.to_str()).unwrap_or("guard-file");
    let aside = path.with_file_name(format!("{name}.corrupt-{now_ms}"));
    fs::rename(path, &aside)?;
    Ok(aside)
}

/// The enforcer rewrites the status file every tick; older than this means it is not running.
pub const STATUS_STALE_MS: i64 = 10_000;
/// The event file keeps only the newest events.
pub const EVENTS_KEPT: usize = 20;

/// One running browser's protection, as `leko browser-status` and voice report it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrowserProtection {
    Protected,
    Unprotected,
    StartingUp,
    Closing,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct BrowserStatusEntry {
    pub bundle_id: String,
    pub name: String,
    pub pid: i32,
    pub protection: BrowserProtection,
    pub heartbeat_age_ms: Option<i64>,
    /// Seconds left before close, only while `protection` is Closing.
    pub closing_in_s: Option<i64>,
}

/// The guard status the enforcer writes each tick, the one source CLI and voice report from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct GuardStatus {
    pub written_at_ms: i64,
    pub armed: bool,
    pub browsers: Vec<BrowserStatusEntry>,
}

impl GuardStatus {
    /// True when the enforcer wrote this status recently enough to trust.
    pub fn is_current(&self, now_ms: i64) -> bool {
        now_ms.saturating_sub(self.written_at_ms) <= STATUS_STALE_MS && self.written_at_ms <= now_ms + STATUS_STALE_MS
    }

    /// The running browsers with no connected Leko extension (Unprotected or Closing). Empty
    /// when the status is not current: an old status makes no claim.
    pub fn without_extension(&self, now_ms: i64) -> Vec<&BrowserStatusEntry> {
        if !self.is_current(now_ms) {
            return Vec::new();
        }
        self.browsers.iter().filter(|entry| matches!(entry.protection, BrowserProtection::Unprotected | BrowserProtection::Closing)).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuardEventKind {
    /// The browser is unprotected and will close after `seconds_left`.
    Warning,
    /// The browser was closed because it stayed unprotected.
    Closed,
    /// Like `Warning`, but the extension runs and only its private-window access is off.
    WarningPrivate,
    /// Like `Closed`, but the extension ran and only its private-window access was off.
    ClosedPrivate,
    /// A warned browser became protected before its close, so it stays open.
    Restored,
    /// Like `Restored`, but the warning was about private-window access.
    RestoredPrivate,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct GuardEvent {
    /// Increases by one per event; voice speaks events above the last id it spoke.
    pub id: u64,
    pub at_ms: i64,
    pub kind: GuardEventKind,
    pub bundle_id: String,
    pub name: String,
    pub seconds_left: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct GuardEventLog {
    pub events: Vec<GuardEvent>,
}

/// Append one event to the event file atomically, keeping the newest `EVENTS_KEPT`. A corrupt
/// event file is set aside first, never overwritten.
pub fn append_guard_event(path: &Path, kind: GuardEventKind, bundle_id: &str, seconds_left: i64, now_ms: i64) -> std::io::Result<GuardEvent> {
    let name = super::browser_catalog::spoken_name(bundle_id);
    append_named_guard_event(path, kind, bundle_id, name, seconds_left, now_ms)
}

/// Like `append_guard_event`, but names the browser itself (for an unlisted browser, its app name).
pub fn append_named_guard_event(
    path: &Path,
    kind: GuardEventKind,
    bundle_id: &str,
    name: &str,
    seconds_left: i64,
    now_ms: i64,
) -> std::io::Result<GuardEvent> {
    let mut log = match read_json::<GuardEventLog>(path) {
        JsonRead::Ok(log) => log,
        JsonRead::Missing => GuardEventLog::default(),
        JsonRead::Bad(_) => {
            set_aside_corrupt(path, now_ms)?;
            GuardEventLog::default()
        }
    };
    let id = log.events.iter().map(|event| event.id).max().unwrap_or(0) + 1;
    let event = GuardEvent { id, at_ms: now_ms, kind, bundle_id: bundle_id.to_string(), name: name.to_string(), seconds_left };
    log.events.push(event.clone());
    let excess = log.events.len().saturating_sub(EVENTS_KEPT);
    log.events.drain(..excess);
    write_json_atomic(path, &log)?;
    Ok(event)
}

/// Events with an id above `last_id`, oldest first. A missing or bad file has none.
pub fn events_after(path: &Path, last_id: u64) -> Vec<GuardEvent> {
    let mut events: Vec<GuardEvent> = read_json::<GuardEventLog>(path)
        .ok()
        .map(|log| log.events.into_iter().filter(|event| event.id > last_id).collect())
        .unwrap_or_default();
    events.sort_by_key(|event| event.id);
    events
}
