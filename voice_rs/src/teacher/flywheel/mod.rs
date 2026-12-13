//! The flywheel: what a turn the Teacher saw becomes. A turn that failed or an unsure route is
//! queued; a thumbs down is read from the ratings file; between turns the grader works the queue
//! and writes entries, and every graded item adds one stamped training row.

pub mod flywheel_rows;
pub mod grader;
pub mod learn;
pub mod pattern_check;
pub mod queue_file;
pub mod rating_notes;
pub mod ratings_sync;

use std::path::Path;

use serde_json::{json, Map, Value};

pub const ROW_VERSION: u64 = 1;

/// Adds one row to `teacher_queue.jsonl`. `kind` says what the grader should do with it and
/// `reason` why it is there; `more` holds the extra fields of that kind.
pub fn enqueue(dir: &Path, kind: &str, reason: &str, utterance: &str, turn_id: u64, more: &[(&str, Value)]) {
    let mut row = Map::new();
    row.insert("v".to_string(), json!(ROW_VERSION));
    row.insert("ts_ms".to_string(), json!(chrono::Utc::now().timestamp_millis()));
    row.insert("kind".to_string(), json!(kind));
    row.insert("reason".to_string(), json!(reason));
    row.insert("utterance".to_string(), json!(utterance));
    row.insert("turn_id".to_string(), json!(turn_id));
    for (key, value) in more {
        row.insert(key.to_string(), value.clone());
    }
    if let Err(problem) = queue_file::append(&queue_file::queue_path(dir), &Value::Object(row)) {
        eprintln!("[leko-voice] teacher queue: {problem}");
    }
}
