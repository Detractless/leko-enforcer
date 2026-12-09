//! Keep the native host working without a Terminal: write the host manifest for every installed
//! supported browser, pointing at the leko-nmh binary. `leko agent install` and every enforcer
//! start call this; running it twice changes nothing.

use std::io::Write;
use std::path::{Path, PathBuf};

use leko_core::enforcement::browser_guard::{host_binary_path, repair_host_manifests, repair_summary};

use super::super::wall_clock_ms;

/// Write the manifests under `home` for `host_binary` and return one plain line saying what changed.
pub fn repair_manifests(home: &Path, host_binary: &Path, now_ms: i64) -> Result<String, String> {
    repair_host_manifests(home, host_binary, now_ms)
        .map(|results| repair_summary(&results))
        .map_err(|error| format!("Could not repair the browser host setup: {error}"))
}

pub fn home_from_env() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// The host binary the manifests should name: `LEKO_BIN_DIR/leko-nmh` when set, else `~/bin/leko-nmh`.
pub fn host_binary_from_env(home: &Path) -> PathBuf {
    match std::env::var_os("LEKO_BIN_DIR") {
        Some(dir) => PathBuf::from(dir).join("leko-nmh"),
        None => host_binary_path(home),
    }
}

/// Repair at enforcer start and say what happened on stderr. A failure is reported, never fatal.
pub fn repair_on_enforcer_start(err: &mut dyn Write) {
    let home = home_from_env();
    match repair_manifests(&home, &host_binary_from_env(&home), wall_clock_ms()) {
        Ok(summary) => {
            let _ = writeln!(err, "{summary}");
        }
        Err(message) => {
            let _ = writeln!(err, "{message}");
        }
    }
}
