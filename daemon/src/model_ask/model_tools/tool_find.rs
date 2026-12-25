//! Finding the user's command. The caller's environment is short (the voice service clears it),
//! so a bare name is looked for in its own PATH and then in the folders where tools usually are.
//! The absolute path found is what gets saved, so later runs do not depend on any PATH.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::fail::Fail;

/// Folders searched after the inherited PATH; `~` is the home folder.
const COMMON: [&str; 10] = [
    "/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin",
    "~/.local/bin", "~/.cargo/bin", "~/.bun/bin", "~/bin",
];

fn folders() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut out: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    for dir in COMMON {
        match (dir.strip_prefix("~/"), &home) {
            (Some(rest), Some(h)) => out.push(h.join(rest)),
            (Some(_), None) => {}
            (None, _) => out.push(PathBuf::from(dir)),
        }
    }
    out.retain(|p| p.is_absolute());
    out
}

/// The PATH a tool is started with: the folders above, joined.
pub fn search_path() -> std::ffi::OsString {
    std::env::join_paths(folders()).unwrap_or_default()
}

fn runnable(path: &Path) -> bool {
    std::fs::metadata(path).map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0).unwrap_or(false)
}

/// The absolute path of a command: an absolute path as typed, or a bare name found in the folders.
pub fn find(command: &str) -> Result<PathBuf, Fail> {
    let missing = || Fail::new("tool_missing", "that command was not found");
    let command = command.trim();
    if command.is_empty() { return Err(missing()); }
    let not_run = || Fail::new("tool_not_run", "that command may not be run");
    if command.contains('/') {
        let path = PathBuf::from(command);
        if !path.is_absolute() || !path.is_file() { return Err(missing()); }
        return if runnable(&path) { Ok(path) } else { Err(not_run()) };
    }
    let mut found_but_locked = false;
    for dir in folders() {
        let path = dir.join(command);
        if path.is_file() {
            if runnable(&path) { return Ok(path); }
            found_but_locked = true;
        }
    }
    Err(if found_but_locked { not_run() } else { missing() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_found_by_name_or_absolute_path_and_must_be_runnable() {
        let sh = find("sh").unwrap();
        assert!(sh.is_absolute());
        assert_eq!(find(sh.to_str().unwrap()).unwrap(), sh);
        assert_eq!(find("no-such-tool-zq").unwrap_err().why, "tool_missing");
        assert_eq!(find("bin/sh").unwrap_err().why, "tool_missing", "a relative path is not taken");
        assert_eq!(find("/etc/hosts").unwrap_err().why, "tool_not_run");
        assert_eq!(find("/no/such/dir/x").unwrap_err().why, "tool_missing");
        assert_eq!(find("  ").unwrap_err().why, "tool_missing");
        assert!(search_path().to_string_lossy().contains("/usr/bin"));
    }
}
