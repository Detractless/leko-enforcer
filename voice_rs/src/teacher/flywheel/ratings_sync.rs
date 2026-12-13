//! Reading the pill's `reply_ratings.jsonl`. Each new thumbs down that carries a turn id is
//! matched to its decision log row. A reply a learned entry gave rejects that entry on the spot
//! and queues it to be graded again; any other reply is queued as rated down. Only whole lines
//! are read, from the offset kept in the counter file, so a line is taken once; an older row
//! without a turn id, a thumbs up and a cleared rating do nothing.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use serde_json::{json, Value};

use super::{enqueue, learn, rating_notes};
use crate::playbook::entry::Status;
use crate::playbook::turn_log::read_row;
use crate::teacher::live_state::counter_file::update;

pub const RATINGS_FILE: &str = "reply_ratings.jsonl";

/// The new whole lines after `offset`, and the offset after them.
fn new_lines(path: &Path, offset: u64) -> (Vec<String>, u64) {
    let Ok(mut file) = File::open(path) else { return (Vec::new(), offset) };
    let len = file.metadata().map_or(0, |m| m.len());
    if len <= offset || file.seek(SeekFrom::Start(offset)).is_err() {
        return (Vec::new(), offset);
    }
    let mut bytes = Vec::new();
    if file.read_to_end(&mut bytes).is_err() {
        return (Vec::new(), offset);
    }
    let Some(end) = bytes.iter().rposition(|b| *b == b'\n') else { return (Vec::new(), offset) };
    let text = String::from_utf8_lossy(&bytes[..end]).into_owned();
    (text.lines().map(str::to_string).collect(), offset + end as u64 + 1)
}

/// The decision log row of `turn_id` as raw json, the last one when ids repeat.
fn log_row(decision_log: &Path, turn_id: u64) -> Option<Value> {
    let text = std::fs::read_to_string(decision_log).ok()?;
    text.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok()).find(|v| read_row(&v.to_string()).is_some_and(|r| r.turn_id == turn_id))
}

/// Takes every new thumbs down. Cheap when the ratings file has not grown.
pub fn sync(decision_log: &Path) {
    let Some(dir) = decision_log.parent().filter(|d| !d.as_os_str().is_empty()) else { return };
    let path = dir.join(RATINGS_FILE);
    let Ok(len) = std::fs::metadata(&path).map(|m| m.len()) else { return };
    let (offset, seen) = update(dir, |c| (c.ratings_offset, c.rated_seen.clone()));
    if len <= offset {
        return;
    }
    let (lines, next) = new_lines(&path, offset);
    let mut taken = Vec::new();
    for line in &lines {
        let Ok(row) = serde_json::from_str::<Value>(line) else { continue };
        let turn_id = row.get("turn_id").and_then(Value::as_u64).unwrap_or(0);
        if row.get("rating").and_then(Value::as_str) != Some("down") || turn_id == 0 {
            continue;
        }
        let again = seen.contains(&turn_id) || taken.contains(&turn_id);
        if again && rating_notes::note_of(&row).is_empty() {
            continue;
        }
        let logged = log_row(decision_log, turn_id);
        if again {
            rating_notes::add_note(dir, &row, turn_id, logged.as_ref());
            continue;
        }
        taken.push(turn_id);
        let reply = row.get("reply").and_then(Value::as_str).unwrap_or_default();
        let mut more = rating_notes::context_fields(&row, logged.as_ref());
        let text_of = |key: &str| logged.as_ref().and_then(|v| v.get(key)).and_then(Value::as_str).unwrap_or_default().to_string();
        let (utterance, playbook_id) = (text_of("utterance"), text_of("playbook_id"));
        if !playbook_id.is_empty() && learn::set_status(dir, &playbook_id, Status::Rejected) {
            more.push(("entry_id", json!(playbook_id)));
            enqueue(dir, "regrade", "thumbs_down", &utterance, turn_id, &more);
        } else {
            more.push(("reply", json!(reply)));
            enqueue(dir, "rated_down", "thumbs_down", &utterance, turn_id, &more);
        }
    }
    update(dir, |c| {
        c.ratings_offset = next;
        c.rated_seen.extend(taken);
    });
}
