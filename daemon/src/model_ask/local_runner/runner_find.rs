//! Finds the llama.cpp server program. It is looked for in two fixed places, or at the one path a
//! test gives. No shell and no PATH search, so nothing else can stand in for it.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const PLACES: [&str; 2] = ["/opt/homebrew/bin/llama-server", "/usr/local/bin/llama-server"];

fn runnable(path: &Path) -> bool {
    std::fs::metadata(path).map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0).unwrap_or(false)
}

/// The server program, or None when llama.cpp is not installed.
pub fn find(test_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = test_path { return runnable(p).then(|| p.to_path_buf()); }
    PLACES.iter().map(PathBuf::from).find(|p| runnable(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_file_and_a_folder_are_not_taken() {
        let dir = tempfile::tempdir().unwrap();
        assert!(find(Some(&dir.path().join("none"))).is_none());
        assert!(find(Some(dir.path())).is_none());
        let plain = dir.path().join("plain");
        std::fs::write(&plain, "x").unwrap();
        assert!(find(Some(&plain)).is_none(), "not runnable");
        std::fs::set_permissions(&plain, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(find(Some(&plain)), Some(plain));
    }
}
