//! The jsonl files of the Teacher (`teacher_queue.jsonl` and the two flywheel files). A row is
//! appended as one whole line in one write, after a newline when the last line was torn. A reader
//! skips a line that does not read, reports each such line once, and never rewrites the file.

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use serde_json::Value;

pub const QUEUE_FILE: &str = "teacher_queue.jsonl";

static REPORTED: AtomicUsize = AtomicUsize::new(0);
static LOCK: Mutex<()> = Mutex::new(());

pub fn queue_path(dir: &Path) -> PathBuf {
    dir.join(QUEUE_FILE)
}

/// One line of a file: its place among the lines and its row when it reads.
#[derive(Debug)]
pub struct Line {
    pub index: usize,
    pub row: Option<Value>,
}

/// How many unreadable lines have been reported so far.
pub fn torn_reports() -> usize {
    REPORTED.load(Ordering::SeqCst)
}

fn last_byte(path: &Path) -> Option<u8> {
    let mut file = fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if len == 0 {
        return None;
    }
    file.seek(SeekFrom::Start(len - 1)).ok()?;
    let mut byte = [0u8; 1];
    file.read_exact(&mut byte).ok()?;
    Some(byte[0])
}

/// Adds one row as one line.
pub fn append(path: &Path, row: &Value) -> Result<(), String> {
    let _held = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut line = serde_json::to_string(row).map_err(|e| e.to_string())?;
    line.push('\n');
    if last_byte(path).is_some_and(|b| b != b'\n') {
        line.insert(0, '\n');
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path).map_err(|e| e.to_string())?;
    file.write_all(line.as_bytes()).map_err(|e| e.to_string())
}

/// Replaces the non empty line number `index` (as `read_lines` counts) with `row`, through a temp
/// file and a rename, so a reader never sees half a file.
pub fn replace_line(path: &Path, index: usize, row: &Value) -> Result<(), String> {
    let _held = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut lines: Vec<String> = text.split('\n').filter(|l| !l.trim().is_empty()).map(str::to_string).collect();
    let slot = lines.get_mut(index).ok_or_else(|| format!("no line {index}"))?;
    *slot = serde_json::to_string(row).map_err(|e| e.to_string())?;
    let temp = path.with_extension("jsonl.tmp");
    fs::write(&temp, lines.join("\n") + "\n").map_err(|e| e.to_string())?;
    fs::rename(&temp, path).map_err(|e| e.to_string())
}

fn reported() -> &'static Mutex<HashSet<(PathBuf, usize, u64)>> {
    static SEEN: OnceLock<Mutex<HashSet<(PathBuf, usize, u64)>>> = OnceLock::new();
    SEEN.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Every non empty line in order. A line that does not read has no row and is reported once.
pub fn read_lines(path: &Path) -> Vec<Line> {
    let Ok(bytes) = fs::read(path) else { return Vec::new() };
    let text = String::from_utf8_lossy(&bytes);
    let mut out = Vec::new();
    for (index, raw) in text.split('\n').filter(|l| !l.trim().is_empty()).enumerate() {
        let row = serde_json::from_str::<Value>(raw.trim()).ok().filter(Value::is_object);
        if row.is_none() {
            let key = (path.to_path_buf(), index, raw.len() as u64);
            if reported().lock().unwrap_or_else(|e| e.into_inner()).insert(key) {
                REPORTED.fetch_add(1, Ordering::SeqCst);
                eprintln!("[leko-voice] {}: line {} does not read and is skipped; the file is left as it is", path.display(), index + 1);
            }
        }
        out.push(Line { index, row });
    }
    out
}

/// The rows that read, in order.
pub fn rows(path: &Path) -> Vec<Value> {
    read_lines(path).into_iter().filter_map(|l| l.row).collect()
}
