//! What a thumbs down says besides the thumb: the user's note, the turns before it and the question
//! that was open. They ride on the queue row (`note`, `earlier`, `waiting_question`) and from there
//! into the grader's request. A note that arrives after its turn was taken fills the queue row when
//! the grader has not read it yet, and otherwise becomes one new `rated_note` row.

use std::path::Path;

use serde_json::{json, Value};

use super::queue_file::{queue_path, read_lines, replace_line};
use super::enqueue;
use crate::teacher::live_state::counter_file::snapshot;
use crate::teacher::prompt::Payload;

fn text(value: &Value, key: &str) -> String {
    value.get(key).and_then(Value::as_str).unwrap_or_default().trim().to_string()
}

/// The note of a rating row, trimmed; empty when there is none.
pub fn note_of(rating: &Value) -> String {
    text(rating, "note")
}

fn earlier_of(source: &Value) -> Vec<(String, String)> {
    let turns = source.get("earlier").and_then(Value::as_array).cloned().unwrap_or_default();
    turns.iter().map(|t| (text(t, "query"), text(t, "reply"))).filter(|(q, r)| !q.is_empty() || !r.is_empty()).collect()
}

/// The queue row fields a rating adds: its note, its earlier turns and the question that was open
/// on that turn (from the decision log row), `null` when none.
pub fn context_fields(rating: &Value, logged: Option<&Value>) -> Vec<(&'static str, Value)> {
    let earlier: Vec<Value> = earlier_of(rating).into_iter().map(|(query, reply)| json!({"query": query, "reply": reply})).collect();
    let waiting = logged.map(|v| text(v, "waiting_question")).filter(|q| !q.is_empty());
    vec![("note", json!(note_of(rating))), ("earlier", Value::Array(earlier)), ("waiting_question", json!(waiting))]
}

/// The grader's request fields for one queue row.
pub fn payload_from_row(row: &Value) -> Payload {
    let waiting = text(row, "waiting_question");
    Payload {
        utterance: text(row, "utterance"),
        waiting_question_id: Some(waiting).filter(|q| !q.is_empty()),
        note: note_of(row),
        earlier: earlier_of(row),
        ..Payload::default()
    }
}

/// True for the queue kinds that come from a thumbs down.
pub fn is_rating(kind: &str) -> bool {
    matches!(kind, "rated_down" | "rated_note" | "regrade")
}

/// What the grader is told after the request for a thumbs down: the reply that was heard and that
/// it may answer `skip` when the complaint is no phrase to learn. Empty for any other kind.
pub fn grader_text(row: &Value) -> String {
    let kind = text(row, "kind");
    if !is_rating(&kind) {
        return String::new();
    }
    let heard = text(row, "reply");
    let heard = if heard.is_empty() { String::new() } else { format!("The reply that got the thumbs down: {heard}\n") };
    format!(
        "{heard}This is a thumbs down. The request holds the user's note, the turns before it and the question that was open. \
         When the complaint is a screen bug, a state bug across several turns or a wording note, and no phrase should be learned, \
         answer {{\"kind\":\"skip\",\"reason\":\"<why>\"}}.\n"
    )
}

/// Takes a note row for a turn whose thumb was already taken.
pub fn add_note(dir: &Path, rating: &Value, turn_id: u64, logged: Option<&Value>) {
    let note = note_of(rating);
    let path = queue_path(dir);
    let done = snapshot(dir).queue_done;
    let lines: Vec<_> = read_lines(&path).into_iter().filter(|l| l.row.as_ref().is_some_and(|r| r.get("turn_id").and_then(Value::as_u64) == Some(turn_id))).collect();
    if lines.iter().any(|l| l.row.as_ref().is_some_and(|r| text(r, "note") == note)) {
        return;
    }
    let open = lines.iter().rev().find(|l| l.index as u64 >= done && l.row.as_ref().is_some_and(|r| is_rating(&text(r, "kind")) && text(r, "note").is_empty()));
    if let Some(Some(mut row)) = open.map(|l| l.row.clone()) {
        for (key, value) in context_fields(rating, logged) {
            let kept = row.get(key).is_some_and(|v| !v.is_null() && v.as_array().map_or(true, |a| !a.is_empty()) && v != &json!(""));
            if key == "note" || !kept {
                row[key] = value;
            }
        }
        if replace_line(&path, open.map_or(0, |l| l.index), &row).is_ok() {
            return;
        }
    }
    let utterance = logged.map(|v| text(v, "utterance")).unwrap_or_default();
    let mut more = context_fields(rating, logged);
    more.push(("reply", json!(text(rating, "reply"))));
    enqueue(dir, "rated_note", "thumbs_down_note", &utterance, turn_id, &more);
}
