//! Writing what the Teacher taught into `learned_playbook.toml`. An entry's id comes from its
//! normalized pattern, so the same sentence updates one entry. The part hashes of what the entry
//! touches are stored with it, so a spec change turns it stale. A file that is empty or broken is
//! never written. Every write holds one lock and goes through the playbook's own save.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

use leko_core::spec_lock;
use toml::{Table, Value};

use super::pattern_check;
use crate::playbook::entry::{parse_book, Book, Entry, Item, Route, Status};
use crate::playbook::file_store::{playbook_path, save};
use crate::playbook::turn_hit::normalize;

static LOCK: Mutex<()> = Mutex::new(());

/// Why `put` refuses a lesson that is the same as the one a thumbs down rejected.
pub const SAME_AS_REJECTED: &str = "the same lesson got a thumbs down, so it is not saved again";

/// What an entry holds.
#[derive(Clone, Debug)]
pub enum Body {
    Answer(String),
    Route(Route),
    Abstain,
}

pub struct Learned<'a> {
    pub utterance: &'a str,
    pub body: Body,
    pub status: Status,
    /// Set for an entry that came from a rated down or failed turn; it is kept first by the grader.
    pub priority: bool,
}

/// The id of the entry for `utterance`.
pub fn id_for(utterance: &str) -> String {
    format!("teacher.{}", &spec_lock::hash_text(&normalize(utterance))[..8])
}

fn hashes_for(body: &Body) -> BTreeMap<String, String> {
    let parts: &[&str] = match body {
        Body::Answer(_) => &["dialogue", "terms"],
        Body::Route(_) => &["ladder", "dialogue", "targets", "schedules", "edit_gate"],
        Body::Abstain => &[],
    };
    let all = &spec_lock::compiled().hashes;
    parts.iter().filter_map(|p| all.get(*p).map(|h| (p.to_string(), h.clone()))).collect()
}

fn open(dir: &Path) -> Result<Book, String> {
    let path = playbook_path(dir);
    if !path.exists() {
        return Ok(Book { items: Vec::new(), rest: Table::new() });
    }
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    parse_book(&text, &spec_lock::compiled().extra_words)
}

/// The entry with `id`, whatever its status, or None.
pub fn entry(dir: &Path, id: &str) -> Option<Entry> {
    open(dir).ok()?.entries().find(|e| e.id == id).cloned()
}

/// Adds or replaces the entry for the utterance and returns its id. The pattern must pass the gate.
pub fn put(dir: &Path, learned: &Learned) -> Result<String, String> {
    let pattern = normalize(learned.utterance);
    pattern_check::check(&pattern)?;
    let _held = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut book = open(dir)?;
    let id = id_for(learned.utterance);
    let mut extra = Table::new();
    extra.insert("source".to_string(), Value::String("teacher".to_string()));
    if learned.priority {
        extra.insert("priority".to_string(), Value::Boolean(true));
    }
    if matches!(learned.body, Body::Abstain) {
        extra.insert("abstain".to_string(), Value::Boolean(true));
    }
    let (templates, route) = match &learned.body {
        Body::Answer(text) => (vec![text.clone()], None),
        Body::Route(route) => (Vec::new(), Some(route.clone())),
        Body::Abstain => (Vec::new(), None),
    };
    let fresh = Entry {
        id: id.clone(),
        status: learned.status,
        patterns: vec![pattern],
        templates,
        route,
        prev_node: None,
        spec_version: spec_lock::compiled().spec_version.clone(),
        hashes: hashes_for(&learned.body),
        extra,
        lines: Vec::new(),
    };
    let slot = book.items.iter_mut().find(|item| matches!(item, Item::Entry(e) if e.id == id));
    // A lesson that got a thumbs down is never saved again as it was, by the live Teacher or by
    // the grader: only a different answer or a different route takes its place.
    if matches!(&slot, Some(Item::Entry(old)) if old.status == Status::Rejected && old.route == fresh.route && old.templates == fresh.templates) {
        return Err(format!("{SAME_AS_REJECTED}: {id}"));
    }
    match slot {
        Some(item) => *item = Item::Entry(fresh),
        None => book.items.push(Item::Entry(fresh)),
    }
    save(&playbook_path(dir), &book)?;
    Ok(id)
}

/// Changes the status of one entry. False when the file or the entry is not there.
pub fn set_status(dir: &Path, id: &str, status: Status) -> bool {
    let _held = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Ok(mut book) = open(dir) else { return false };
    let mut found = false;
    for item in &mut book.items {
        if let Item::Entry(entry) = item {
            if entry.id == id {
                entry.status = status;
                found = true;
            }
        }
    }
    found && save(&playbook_path(dir), &book).is_ok()
}

/// True when a live abstain marker holds the normalized `utterance`.
pub fn is_marked_abstain(entries: &[Entry], utterance: &str) -> bool {
    let said = normalize(utterance);
    entries.iter().any(|e| e.status == Status::Live && e.extra.get("abstain").and_then(Value::as_bool) == Some(true) && e.prev_node.is_none() && e.patterns.iter().any(|p| normalize(p) == said))
}
