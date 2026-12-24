//! Free disk space, read from `df`, and the rule that 1000 MB must stay free after a download.

use std::path::Path;
use std::process::Command;

use leko_core::model_catalog::RESERVE_MB;

/// Free bytes on the disk holding `path` (or its nearest existing parent).
pub fn free_bytes(path: &Path) -> Option<u64> {
    let mut at = path;
    while !at.exists() { at = at.parent()?; }
    let out = Command::new("df").args(["-k", "-P"]).arg(at).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let kb: u64 = text.lines().nth(1)?.split_whitespace().nth(3)?.parse().ok()?;
    Some(kb.saturating_mul(1024))
}

/// True when `need` more bytes fit and still leave the reserve free. `pretend_mb` replaces the
/// real free space (tests only). If the free space cannot be read, the download goes on.
pub fn has_room(path: &Path, need: u64, pretend_mb: Option<u64>) -> bool {
    let free = match pretend_mb {
        Some(mb) => mb.saturating_mul(1_000_000),
        None => match free_bytes(path) { Some(b) => b, None => return true },
    };
    free >= need.saturating_add(RESERVE_MB * 1_000_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reserve_of_1000_mb_stays_free() {
        let dir = std::env::temp_dir();
        assert!(!has_room(&dir, 1000, Some(1000)));
        assert!(has_room(&dir, 1000, Some(1001)));
        assert!(!has_room(&dir, 600_000_000, Some(1599)));
        assert!(has_room(&dir, 600_000_000, Some(1600)));
    }
}
