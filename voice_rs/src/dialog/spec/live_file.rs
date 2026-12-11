//! The live dialogue file on disk: where it is, and writing the default there once.

use std::path::{Path, PathBuf};

/// `LEKO_DIALOGUE_FILE` when set (tests), else `~/Library/Application Support/Leko/maeve-dialogue.toml`.
pub fn live_path() -> PathBuf {
    if let Some(path) = std::env::var_os("LEKO_DIALOGUE_FILE") {
        return PathBuf::from(path);
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    home.join("Library/Application Support/Leko/maeve-dialogue.toml")
}

/// Writes `default` to `path` when no file is there. The text goes to a temp file first and is
/// linked into place, so a crash never leaves half a file and an existing file is never
/// replaced. Returns true when this call made the file.
pub fn ensure_created(path: &Path, default: &str) -> Result<bool, String> {
    if path.exists() {
        return Ok(false);
    }
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let serial = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temp = folder.join(format!(".maeve-dialogue-{}-{serial}.tmp", std::process::id()));
    std::fs::write(&temp, default).map_err(|e| e.to_string())?;
    let linked = std::fs::hard_link(&temp, path);
    let _ = std::fs::remove_file(&temp);
    match linked {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}
