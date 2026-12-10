//! The `muteVoice` choice in `pill-config.json`.
//!
//! A config that is missing, empty or not a JSON object means voice on, is reported on stderr
//! and is never written: a mute click on such a file changes only the flag in memory (nothing
//! is created for a missing file). A good config keeps every other key and is replaced by a
//! temp file and a rename, so a crash cannot leave it half written.

use std::fs;
use std::io::Write;
use std::path::Path;

use serde_json::{json, Value};

pub const KEY: &str = "muteVoice";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigState {
    Good,
    Missing,
    Empty,
    Corrupt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loaded {
    pub muted: bool,
    pub state: ConfigState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    /// The file now holds the choice.
    Written,
    /// The file is not a good config; it was left as it was.
    Skipped(ConfigState),
    /// The write failed; the old file is whole.
    Failed(String),
}

fn read(path: &Path) -> (ConfigState, Option<Value>) {
    let Ok(raw) = fs::read_to_string(path) else {
        return if path.exists() { (ConfigState::Corrupt, None) } else { (ConfigState::Missing, None) };
    };
    if raw.trim().is_empty() {
        return (ConfigState::Empty, None);
    }
    match serde_json::from_str::<Value>(&raw) {
        Ok(v) if v.is_object() => (ConfigState::Good, Some(v)),
        _ => (ConfigState::Corrupt, None),
    }
}

fn report(path: &Path, state: ConfigState, what: &str) {
    if state != ConfigState::Good {
        eprintln!("[leko-voice] pill-config {state:?} at {}: {what}", path.display());
    }
}

/// Reads the saved choice. Anything but a true `muteVoice` in a good config means voice on.
pub fn load(path: &Path) -> Loaded {
    let (state, cfg) = read(path);
    report(path, state, "voice stays on");
    let muted = cfg.and_then(|c| c.get(KEY).and_then(Value::as_bool)).unwrap_or(false);
    Loaded { muted, state }
}

/// Saves the choice next to the other keys with a temp file and a rename.
pub fn save(path: &Path, muted: bool) -> Saved {
    let (state, cfg) = read(path);
    let Some(mut cfg) = cfg else {
        report(path, state, "left as it is, the choice is kept in memory only");
        return Saved::Skipped(state);
    };
    cfg[KEY] = json!(muted);
    let tmp = path.with_extension("tmp");
    let written = fs::File::create(&tmp)
        .and_then(|mut f| f.write_all(cfg.to_string().as_bytes()).and_then(|()| f.sync_all()))
        .and_then(|()| fs::rename(&tmp, path));
    match written {
        Ok(()) => Saved::Written,
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            eprintln!("[leko-voice] pill-config could not be saved: {e}");
            Saved::Failed(e.to_string())
        }
    }
}
