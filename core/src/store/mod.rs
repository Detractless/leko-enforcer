pub mod atomic;
pub mod description_file;
pub mod native_json;
pub mod proof_state;
pub mod rule_name_cleanup;
pub mod rules_migration;
pub mod spec_lock;
pub mod version;

use std::path::{Path, PathBuf};

pub use atomic::{commit_temp, load, lock, lock_within, save, save_over, write_temp, FileLock};
pub use native_json::NativeStore;
pub use version::{check_version, CURRENT_VERSION};

/// The pill config folder: `LEKO_PILL_CONFIG_DIR`, else `~/Library/Application Support/Leko`.
pub fn default_pill_config_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("LEKO_PILL_CONFIG_DIR") {
        return PathBuf::from(dir);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join("Library/Application Support/Leko")
}

/// The handoff file the daemon writes and voice reads: `LEKO_BLOCK_HANDOFF_PATH`, else
/// `block-handoff.json` in `~/Library/Application Support/Leko`.
pub fn default_handoff_path() -> PathBuf {
    if let Ok(p) = std::env::var("LEKO_BLOCK_HANDOFF_PATH") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join("Library/Application Support/Leko/block-handoff.json")
}

/// The rules file for a pill config folder: an absolute `store_path` in its
/// `leko-settings.json`, else `rules.json` in the folder. The CLI, voice and daemon share it.
pub fn rules_path_in(pill_config_dir: &Path) -> PathBuf {
    let configured = std::fs::read_to_string(pill_config_dir.join("leko-settings.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|value| value.get("store_path").and_then(|item| item.as_str()).map(str::to_string));
    match configured {
        Some(path) if Path::new(&path).is_absolute() => PathBuf::from(path),
        _ => pill_config_dir.join("rules.json"),
    }
}
