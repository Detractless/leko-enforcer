//! Finding the local CLI. An absolute `command` in `teacher.toml` wins and has no fallback; a
//! bare name is looked for in the policy folders (`~` is the home folder), then in the search
//! path. A missing file, a folder or a file that cannot run is not found. A debug build never
//! reads the folders or the process path unless `teacher.toml` names them (or the real run switch
//! is set), so no test finds the CLI of the machine it runs on.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use super::settings::Settings;

/// A file that exists, is not a folder and has an execute bit.
pub fn is_runnable(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// `dir` with a leading `~` replaced by `home`.
pub fn expand(dir: &str, home: Option<&str>) -> PathBuf {
    match (dir.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => Path::new(home).join(rest),
        _ => PathBuf::from(dir),
    }
}

fn may_search(settings: &Settings) -> bool {
    !cfg!(debug_assertions) || settings.explicit_search || std::env::var_os("LEKO_TEACHER_REAL_CLI").is_some()
}

/// The folders searched, in order: the policy folders, then the search path.
pub fn search_path(settings: &Settings) -> Vec<PathBuf> {
    if !may_search(settings) {
        return Vec::new();
    }
    let home = std::env::var("HOME").ok();
    let mut dirs: Vec<PathBuf> = settings.search_dirs.iter().map(|d| expand(d, home.as_deref())).collect();
    let path = settings.path.clone().or_else(|| std::env::var("PATH").ok()).unwrap_or_default();
    dirs.extend(std::env::split_paths(&path).filter(|p| !p.as_os_str().is_empty()));
    dirs
}

/// The path text the child gets.
pub fn path_value(settings: &Settings) -> String {
    let dirs = search_path(settings);
    if dirs.is_empty() {
        return "/usr/bin:/bin".to_string();
    }
    std::env::join_paths(dirs).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

#[cfg(debug_assertions)]
const FAKE_SWITCH: &str = "LEKO_TEACHER_FAKE_CLI";

#[cfg(debug_assertions)]
fn fake() -> Option<PathBuf> {
    std::env::var_os(FAKE_SWITCH).map(PathBuf::from).filter(|p| is_runnable(p))
}

#[cfg(not(debug_assertions))]
fn fake() -> Option<PathBuf> {
    None
}

/// The CLI to run, or None when there is none.
pub fn find(settings: &Settings) -> Option<PathBuf> {
    if let Some(path) = fake() {
        return Some(path);
    }
    let Settings { command: ref raw, .. } = *settings;
    let command = raw.trim();
    if command.is_empty() {
        return None;
    }
    if command.starts_with('/') {
        return Some(PathBuf::from(command)).filter(|p| is_runnable(p));
    }
    search_path(settings).into_iter().map(|dir| dir.join(command)).find(|p| is_runnable(p))
}
