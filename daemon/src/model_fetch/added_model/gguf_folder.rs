//! The folder check for a downloaded model file. A folder made for an added model holds one
//! file that starts like a model file (right start, version 2 or 3) and nothing else. The engine
//! check does not fit this kind of folder.

use std::io::Read;
use std::path::Path;

fn starts_right(path: &Path) -> bool {
    let mut head = [0u8; 8];
    let read = std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut head));
    read.is_ok() && &head[..4] == b"GGUF" && matches!(u32::from_le_bytes([head[4], head[5], head[6], head[7]]), 2 | 3)
}

/// True when `dir` holds a `.gguf` file; whether it is the right one is decided by `accepts`.
pub fn holds_model(dir: &Path) -> bool {
    std::fs::read_dir(dir).map(|rows| rows.flatten().any(|e| e.file_name().to_string_lossy().to_ascii_lowercase().ends_with(".gguf"))).unwrap_or(false)
}

/// One regular file, named .gguf, with the right start and a plausible size.
pub fn accepts(dir: &Path) -> bool {
    let Ok(rows) = std::fs::read_dir(dir) else { return false };
    let files: Vec<_> = rows.flatten().collect();
    let [only] = files.as_slice() else { return false };
    let path = only.path();
    let named = only.file_name().to_string_lossy().to_ascii_lowercase().ends_with(".gguf");
    let big_enough = std::fs::metadata(&path).map(|m| m.is_file() && m.len() >= 1024).unwrap_or(false);
    named && big_enough && starts_right(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_model_file_with_the_right_start_is_taken_and_nothing_else() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        assert!(!accepts(dir) && !holds_model(dir));
        let mut good = b"GGUF".to_vec();
        good.extend(3u32.to_le_bytes());
        good.resize(2048, 0);
        std::fs::write(dir.join("m.gguf"), &good).unwrap();
        assert!(accepts(dir) && holds_model(dir));
        std::fs::write(dir.join("extra.txt"), "x").unwrap();
        assert!(!accepts(dir), "another file in the folder");
        std::fs::remove_file(dir.join("extra.txt")).unwrap();
        good[4] = 9;
        std::fs::write(dir.join("m.gguf"), &good).unwrap();
        assert!(!accepts(dir), "a version that is not used");
    }
}
