//! The live dialogue file on disk: where it is, writing the default there once, and keeping an
//! unedited copy in step with the build.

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

/// The file beside the live file that holds the built-in words the live file was copied from:
/// `maeve-dialogue.base.toml` for `maeve-dialogue.toml`. A line the live file holds exactly as
/// its base does was never edited, so it does not hide the line of a newer build.
pub fn base_path(live: &Path) -> PathBuf {
    let stem = live.file_stem().and_then(|stem| stem.to_str()).unwrap_or("maeve-dialogue");
    live.with_file_name(format!("{stem}.base.toml"))
}

/// Writes `text` to `path` through a temp file and a rename, so a crash never leaves half a file.
fn write_over(path: &Path, text: &str) -> Result<(), String> {
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&temp, path).map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        e.to_string()
    })
}

/// Copies `text` to `<file>.<day>.bak` beside `path`, or `<file>.<day>.2.bak` and so on when that
/// name is taken. A copy that is already there is never written over.
fn keep_copy(path: &Path, text: &str, day: &str) -> Result<PathBuf, String> {
    use std::io::Write;
    let name = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
    for number in 1..100 {
        let count = if number == 1 { String::new() } else { format!(".{number}") };
        let copy = path.with_file_name(format!("{name}.{day}{count}.bak"));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&copy) {
            Ok(mut file) => return file.write_all(text.as_bytes()).map(|()| copy).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Err(format!("too many copies of {name} for {day}"))
}

/// App start, after `ensure_created`: brings a live file nobody edited up to this build. A file
/// that still equals its base while the build's words moved is copied to a dated `.bak`, then
/// the file and its base take `default`. An edited file is left alone, and so is a file with no
/// base (one made before base files): nothing is guessed. Returns the copy when the file was
/// renewed.
pub fn renew_unedited(path: &Path, default: &str, day: &str) -> Result<Option<PathBuf>, String> {
    let base = base_path(path);
    let Ok(live_text) = std::fs::read_to_string(path) else { return Ok(None) };
    let base_text = std::fs::read_to_string(&base).ok();
    if live_text == default {
        // A new file, or a start that stopped between the two writes below: the base follows.
        if base_text.as_deref() != Some(default) {
            write_over(&base, default)?;
        }
        return Ok(None);
    }
    if base_text.as_deref() != Some(live_text.as_str()) {
        return Ok(None);
    }
    let copy = keep_copy(path, &live_text, day)?;
    write_over(path, default)?;
    write_over(&base, default)?;
    Ok(Some(copy))
}
