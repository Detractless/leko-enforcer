//! Write a file as temp, sync, rename, so a write cut off halfway leaves the last good file.

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use crate::error::{CoreError, CoreResult};

/// Write `bytes` to `path` through a synced temp file and a rename.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> CoreResult<()> {
    write_atomic_with(path, |file| file.write_all(bytes))
}

/// Let `fill` write the temp file. If it fails, or the sync or rename fails, the temp file is
/// removed and the file at `path` is left exactly as it was.
pub fn write_atomic_with(path: &Path, fill: impl FnOnce(&mut File) -> std::io::Result<()>) -> CoreResult<()> {
    let temp = path.with_extension("tmp");
    let attempt = (|| -> std::io::Result<()> {
        if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let mut file = File::create(&temp)?;
        fill(&mut file)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    match attempt {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = fs::remove_file(&temp);
            Err(CoreError::Io(error.to_string()))
        }
    }
}
