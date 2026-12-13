//! The learned playbook as data: entries read from `learned_playbook.toml` and written back. An
//! older file (no `v`, entries without a status or hashes) still reads. An entry that does not
//! read is kept as the raw value it was and written back unchanged on the next save, and fields
//! this program does not know stay on their entry.

use std::collections::BTreeMap;

use toml::{Table, Value};

use super::teacher_check::check_line;

pub const MAX_PATTERNS: usize = 8;
pub const MAX_TEMPLATES: usize = 4;
/// The shape version written on save. A file without `v` is version 1.
pub const BOOK_VERSION: i64 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Live,
    Pending,
    Stale,
    Rejected,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Status::Live => "live",
            Status::Pending => "pending",
            Status::Stale => "stale",
            Status::Rejected => "rejected",
        }
    }

    pub fn from_name(name: &str) -> Option<Status> {
        [Status::Live, Status::Pending, Status::Stale, Status::Rejected].into_iter().find(|s| s.name() == name)
    }
}

/// What the router would have said: its label, its sub label and the sentence it understood.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub label: String,
    pub sub_label: String,
    pub sentence: String,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String,
    pub status: Status,
    pub patterns: Vec<String>,
    pub templates: Vec<String>,
    pub route: Option<Route>,
    /// The question node that must be waiting for this entry to match; none means no question.
    pub prev_node: Option<String>,
    pub spec_version: String,
    /// The policy hash of each part this entry touches, when it was learned.
    pub hashes: BTreeMap<String, String>,
    /// Fields this program does not know, kept as they were.
    pub extra: Table,
    /// The template lines that passed the reply checker, at most `MAX_TEMPLATES`. Not saved.
    pub lines: Vec<String>,
}

pub enum Item {
    Entry(Entry),
    Raw(Value),
}

pub struct Book {
    pub items: Vec<Item>,
    /// Top level keys other than `v` and `entry`, kept as they were.
    pub rest: Table,
}

fn text_of(value: Option<Value>) -> Option<String> {
    match value {
        Some(Value::String(text)) => Some(text),
        _ => None,
    }
}

fn texts_of(value: Value) -> Option<Vec<String>> {
    value.as_array()?.iter().map(|item| item.as_str().map(str::to_string)).collect()
}

fn read_route(value: Value) -> Result<Route, String> {
    let Value::Table(mut table) = value else { return Err("a route must be a table".to_string()) };
    let label = text_of(table.remove("label")).ok_or("a route needs a label")?;
    let sentence = text_of(table.remove("sentence")).ok_or("a route needs a sentence")?;
    Ok(Route { label, sub_label: text_of(table.remove("sub_label")).unwrap_or_default(), sentence })
}

fn read_entry(raw: &Value, extra_words: &[String]) -> Result<Entry, String> {
    let mut table = raw.as_table().cloned().ok_or("an entry must be a table")?;
    let id = text_of(table.remove("id")).ok_or("an entry needs an id")?;
    let patterns = table.remove("patterns").and_then(texts_of).ok_or("patterns must be a list of text")?;
    let templates = match table.remove("templates") {
        None => Vec::new(),
        Some(value) => texts_of(value).ok_or("templates must be a list of text")?,
    };
    let route = table.remove("route").map(read_route).transpose()?;
    let status = match table.remove("status") {
        None => Status::Live,
        Some(Value::String(name)) => Status::from_name(&name).ok_or("unknown status")?,
        Some(_) => return Err("status must be text".to_string()),
    };
    let hashes = match table.remove("hashes") {
        None => BTreeMap::new(),
        Some(Value::Table(t)) => t.into_iter().map(|(k, v)| text_of(Some(v)).map(|v| (k, v)).ok_or("a hash must be text")).collect::<Result<_, _>>()?,
        Some(_) => return Err("hashes must be a table".to_string()),
    };
    let prev_node = text_of(table.remove("prev_node")).filter(|node| !node.is_empty());
    let spec_version = text_of(table.remove("spec_version")).unwrap_or_default();
    // Each line is checked alone: a line that fails is dropped and the others still rotate.
    let lines = templates.iter().take(MAX_TEMPLATES).filter(|line| check_line(line, &patterns, extra_words).is_ok()).cloned().collect();
    Ok(Entry { id, status, patterns, templates, route, prev_node, spec_version, hashes, extra: table, lines })
}

/// Reads a playbook file. An empty or broken file is an error with the problem; the caller
/// reports it and leaves the file as it is.
pub fn parse_book(text: &str, extra_words: &[String]) -> Result<Book, String> {
    if text.trim().is_empty() {
        return Err("the file is empty".to_string());
    }
    let mut table: Table = toml::from_str(text).map_err(|e| e.message().to_string())?;
    table.remove("v");
    let mut items = Vec::new();
    match table.remove("entry") {
        Some(Value::Array(list)) => {
            for raw in list {
                items.push(read_entry(&raw, extra_words).map(Item::Entry).unwrap_or(Item::Raw(raw)));
            }
        }
        Some(other) => {
            table.insert("entry".to_string(), other);
        }
        None => {}
    }
    Ok(Book { items, rest: table })
}

fn strings(items: &[String]) -> Value {
    Value::Array(items.iter().cloned().map(Value::String).collect())
}

fn entry_value(entry: &Entry) -> Value {
    let mut table = entry.extra.clone();
    table.insert("id".to_string(), Value::String(entry.id.clone()));
    table.insert("status".to_string(), Value::String(entry.status.name().to_string()));
    table.insert("patterns".to_string(), strings(&entry.patterns));
    if !entry.templates.is_empty() {
        table.insert("templates".to_string(), strings(&entry.templates));
    }
    if let Some(route) = &entry.route {
        let mut r = Table::new();
        r.insert("label".to_string(), Value::String(route.label.clone()));
        r.insert("sub_label".to_string(), Value::String(route.sub_label.clone()));
        r.insert("sentence".to_string(), Value::String(route.sentence.clone()));
        table.insert("route".to_string(), Value::Table(r));
    }
    if let Some(node) = &entry.prev_node {
        table.insert("prev_node".to_string(), Value::String(node.clone()));
    }
    if !entry.spec_version.is_empty() {
        table.insert("spec_version".to_string(), Value::String(entry.spec_version.clone()));
    }
    if !entry.hashes.is_empty() {
        let hashes = entry.hashes.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect();
        table.insert("hashes".to_string(), Value::Table(hashes));
    }
    Value::Table(table)
}

impl Book {
    /// The file text: every entry, readable or not, in its place.
    pub fn to_text(&self) -> Result<String, String> {
        let mut table = self.rest.clone();
        table.insert("v".to_string(), Value::Integer(BOOK_VERSION));
        let list = self.items.iter().map(|item| match item {
            Item::Entry(entry) => entry_value(entry),
            Item::Raw(raw) => raw.clone(),
        });
        table.insert("entry".to_string(), Value::Array(list.collect()));
        toml::to_string(&table).map_err(|e| e.to_string())
    }

    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.items.iter().filter_map(|item| if let Item::Entry(entry) = item { Some(entry) } else { None })
    }
}
