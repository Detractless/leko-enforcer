//! `learned_playbook.toml` in the support folder: found from the decision log's folder, read
//! only when its change time or size differs from the last read, reported once when it is empty or
//! broken and then left byte for byte, and saved by a temp file and a rename. The seed entries
//! always answer; a missing or broken file leaves the seed alone.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

use leko_core::spec_lock;

use super::entry::{parse_book, Book, Entry, Status};
use super::part_hashes::mark_stale;

pub const FILE_NAME: &str = "learned_playbook.toml";
const SEED_TEXT: &str = include_str!("../../dialogue/seed_playbook.toml");

type Stamp = Option<(SystemTime, u64)>;

#[derive(Default)]
struct State {
    loaded: bool,
    stamp: Stamp,
    served: Arc<Vec<Entry>>,
    reads: usize,
    reports: usize,
    problem: Option<String>,
}

fn states() -> &'static Mutex<HashMap<PathBuf, State>> {
    static STATES: OnceLock<Mutex<HashMap<PathBuf, State>>> = OnceLock::new();
    STATES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The folder every learned file lives in: the one that holds the decision log. An empty log
/// path means no support folder, so nothing learned is read or written.
pub fn support_dir(decision_log_path: &Path) -> Option<PathBuf> {
    decision_log_path.parent().filter(|dir| !dir.as_os_str().is_empty()).map(Path::to_path_buf)
}

pub fn playbook_path(support: &Path) -> PathBuf {
    support.join(FILE_NAME)
}

/// The entries that ship with the program, read once.
pub fn seed() -> &'static [Entry] {
    static SEED: OnceLock<Vec<Entry>> = OnceLock::new();
    SEED.get_or_init(|| match parse_book(SEED_TEXT, &spec_lock::compiled().extra_words) {
        Ok(book) => book.entries().cloned().collect(),
        Err(problem) => {
            eprintln!("[leko-voice] seed playbook: {problem}");
            Vec::new()
        }
    })
}

fn stamp(path: &Path) -> Stamp {
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// Saves by temp file and rename, so a failed write leaves the old file.
pub fn save(path: &Path, book: &Book) -> Result<(), String> {
    let text = book.to_text()?;
    let temp = path.with_extension("toml.tmp");
    fs::write(&temp, text).map_err(|e| e.to_string())?;
    fs::rename(&temp, path).map_err(|e| e.to_string())
}

fn reload(path: &Path, now: Stamp, state: &mut State) {
    let policy = spec_lock::compiled();
    let mut served = seed().to_vec();
    state.problem = None;
    state.loaded = true;
    state.stamp = now;
    if now.is_some() {
        state.reads += 1;
        match fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|text| parse_book(&text, &policy.extra_words)) {
            Ok(mut book) => {
                if mark_stale(&mut book, &policy.hashes) && save(path, &book).is_ok() {
                    state.stamp = stamp(path);
                }
                served.extend(book.entries().filter(|e| e.status == Status::Live).cloned());
            }
            Err(problem) => {
                state.reports += 1;
                eprintln!("[leko-voice] {}: {problem}; the file is left as it is and the seed alone answers", path.display());
                state.problem = Some(problem);
            }
        }
    }
    state.served = Arc::new(served);
}

/// The entries a turn may serve: the seed and the live learned ones. The file is read again only
/// when its change time or size differs from the last read.
pub fn served(path: &Path) -> Arc<Vec<Entry>> {
    let now = stamp(path);
    let mut map = states().lock().unwrap_or_else(|e| e.into_inner());
    let state = map.entry(path.to_path_buf()).or_default();
    if !state.loaded || state.stamp != now {
        reload(path, now, state);
    }
    Arc::clone(&state.served)
}

/// How many times the file at `path` was read, how many problems were reported, and the last one.
pub fn counts(path: &Path) -> (usize, usize, Option<String>) {
    let map = states().lock().unwrap_or_else(|e| e.into_inner());
    map.get(path).map_or((0, 0, None), |s| (s.reads, s.reports, s.problem.clone()))
}
