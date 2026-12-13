//! `teacher_counter.json` in the support folder: how many live and grader calls today, how far the
//! grader has read the queue, how far the ratings file has been read and which rated turns were
//! already taken. Saved by a temp file and a rename, so a restart picks up where it stopped. A new
//! local day starts the call counts from zero.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

pub const FILE_NAME: &str = "teacher_counter.json";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Counter {
    pub day: String,
    pub live: u64,
    pub grade: u64,
    /// Queue lines the grader has finished with.
    pub queue_done: u64,
    /// Bytes of the ratings file already read.
    pub ratings_offset: u64,
    /// Turn ids whose thumbs down was already taken.
    pub rated_seen: Vec<u64>,
}

#[derive(Clone, Copy)]
pub enum Kind {
    Live,
    Grade,
}

static LOCK: Mutex<()> = Mutex::new(());

fn path_of(dir: &Path) -> PathBuf {
    dir.join(FILE_NAME)
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// Reads, lets `change` edit, saves. The whole step holds one lock.
pub fn update<R>(dir: &Path, change: impl FnOnce(&mut Counter) -> R) -> R {
    let _held = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = path_of(dir);
    let mut counter: Counter = fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if counter.day != today() {
        counter.day = today();
        counter.live = 0;
        counter.grade = 0;
    }
    let out = change(&mut counter);
    if let Ok(text) = serde_json::to_string(&counter) {
        let temp = path.with_extension("json.tmp");
        if fs::write(&temp, text).is_ok() {
            let _ = fs::rename(&temp, &path);
        }
    }
    out
}

/// Takes one call of `kind` when today's count is under `cap`. A cap of zero always refuses.
pub fn take(dir: &Path, kind: Kind, cap: u64) -> bool {
    update(dir, |c| {
        let used = match kind {
            Kind::Live => &mut c.live,
            Kind::Grade => &mut c.grade,
        };
        if *used >= cap {
            return false;
        }
        *used += 1;
        true
    })
}

/// The highest turn id in `rated_seen`, read without writing anything; 0 when the file is
/// missing or does not read.
pub fn highest_rated(dir: &Path) -> u64 {
    let _held = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let counter: Option<Counter> = fs::read_to_string(path_of(dir)).ok().and_then(|t| serde_json::from_str(&t).ok());
    counter.and_then(|c| c.rated_seen.into_iter().max()).unwrap_or(0)
}

pub fn snapshot(dir: &Path) -> Counter {
    update(dir, |c| c.clone())
}
