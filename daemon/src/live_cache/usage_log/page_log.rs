//! The page log (`evaluations.jsonl`): one line per page, moved to `evaluations.1.jsonl` once it
//! passes 5 MB. One older copy is kept; a copy older than that is replaced.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

/// The log is rotated when it is larger than this many bytes.
pub const LOG_LIMIT: u64 = 5 * 1024 * 1024;

static APPEND: Mutex<()> = Mutex::new(());

/// Append one line, rotating first when the file is over the limit. Failures are ignored so a
/// full disk never holds up a page verdict.
pub fn append_line(path: &Path, line: &str) {
    let _one_writer = APPEND.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if fs::metadata(path).is_ok_and(|meta| meta.len() > LOG_LIMIT) {
        let _ = fs::rename(path, path.with_extension("1.jsonl"));
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{line}");
    }
}
