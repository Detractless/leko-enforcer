//! Matching a spoken sentence against the live playbook entries. A hit is exact: the sentence in
//! lower case, without end punctuation or extra spaces, equals one of the entry's patterns. While
//! a question is waiting only an entry that names that question can match, and with none waiting
//! an entry that names one cannot.

use super::entry::{Entry, Route, Status, MAX_PATTERNS};
use super::live_values::{fill, LiveCtx};
use crate::dialog::spec::spec_lists::next_index;

/// What a hit gives the turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hit {
    /// A finished reply with its live values filled.
    Reply { id: String, text: String },
    /// The router's own output shape, for the same dispatch a spoken request goes through.
    Route { id: String, route: Route },
}

/// A sentence as a pattern is compared: lower case, one space between words, no end marks.
pub fn normalize(text: &str) -> String {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    words.join(" ").trim_end_matches(['.', '!', '?', ',', ';', ' ']).to_string()
}

/// The first live entry that answers `utterance`, or None so the router goes on.
pub fn find(entries: &[Entry], utterance: &str, waiting: Option<&str>, live: &LiveCtx) -> Option<Hit> {
    let said = normalize(utterance);
    if said.is_empty() {
        return None;
    }
    for entry in entries.iter().filter(|e| e.status == Status::Live && e.prev_node.as_deref() == waiting) {
        if !entry.patterns.iter().take(MAX_PATTERNS).any(|pattern| normalize(pattern) == said) {
            continue;
        }
        if let Some(route) = &entry.route {
            return Some(Hit::Route { id: entry.id.clone(), route: route.clone() });
        }
        if entry.lines.is_empty() {
            continue;
        }
        let line = &entry.lines[next_index(&format!("playbook.{}", entry.id), entry.lines.len())];
        // An entry that cannot be filled is skipped; the next one, or the router, answers.
        if let Some(text) = fill(line, live) {
            return Some(Hit::Reply { id: entry.id.clone(), text });
        }
    }
    None
}
