//! The models the user added, kept in `added-models.json` beside `pill-config.json`. Only the
//! helper program `leko-model-ask` writes it; the voice service and the bar read it. A key is
//! never kept here: it lives in the Keychain under the entry's id.
//!
//! A missing file is an empty list. An empty or broken file is reported in one plain line, is left
//! byte for byte as it is, and no add is accepted until the user fixes it.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use super::local_entry;

pub const FILE_NAME: &str = "added-models.json";
pub const VERSION: u64 = 1;
/// Ids the bar already uses for its own models and tools.
const BUILT_IN_IDS: [&str; 4] = ["instant", "claude", "gemini", "codex"];
const MAX_ID: usize = 60;
/// The longest name or model name the add forms take, so a row always fits the bar.
pub const MAX_NAME: usize = 60;

/// The extra field that holds what the model's page shows (maker, license, since, description).
/// It is not part of what makes two entries the same model.
pub const ABOUT: &str = "about";

/// One added model. `kind` is "key" or "tool" today; later kinds keep their own fields.
#[derive(Clone, Debug, PartialEq)]
pub struct AddedEntry {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub fields: Map<String, Value>,
}

impl AddedEntry {
    pub fn text(&self, key: &str) -> Option<&str> { self.fields.get(key).and_then(Value::as_str) }

    pub fn to_value(&self) -> Value {
        let mut out = Map::new();
        out.insert("id".into(), json!(self.id));
        out.insert("name".into(), json!(self.name));
        out.insert("kind".into(), json!(self.kind));
        for (k, v) in &self.fields { out.insert(k.clone(), v.clone()); }
        Value::Object(out)
    }

    fn from_value(value: &Value) -> Result<AddedEntry, String> {
        let obj = value.as_object().ok_or("an entry is not an object")?;
        let text = |key: &str| obj.get(key).and_then(Value::as_str).filter(|t| !t.trim().is_empty()).map(str::to_string);
        let id = text("id").ok_or("an entry has no id")?;
        if !is_valid_id(&id) { return Err(format!("the entry \"{id}\" has an id that is not allowed")); }
        let name = text("name").ok_or_else(|| format!("the entry \"{id}\" has no name"))?;
        let kind = text("kind").ok_or_else(|| format!("the entry \"{id}\" has no kind"))?;
        let fields = obj.iter().filter(|(k, _)| !["id", "name", "kind"].contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
        Ok(AddedEntry { id, name, kind, fields })
    }
}

/// A local entry that did not pass its checks: named in one line, skipped by every reader and
/// written back exactly as it was read, so a later save does not lose it.
#[derive(Clone, Debug, PartialEq)]
pub struct BadEntry {
    pub raw: Value,
    pub line: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AddedList {
    pub entries: Vec<AddedEntry>,
    pub bad: Vec<BadEntry>,
}

impl AddedEntry {
    /// True for a model that runs on this Mac (a picked file or a downloaded one).
    pub fn is_local(&self) -> bool { local_entry::is_local_kind(&self.kind) }
}

impl AddedList {
    pub fn find(&self, id: &str) -> Option<&AddedEntry> { self.entries.iter().find(|e| e.id == id) }

    fn id_taken(&self, id: &str) -> bool {
        self.find(id).is_some() || self.bad.iter().any(|b| b.raw.get("id").and_then(Value::as_str) == Some(id))
    }

    /// Adds a model unless the same one is there: same kind and same fields. Returns the id and
    /// whether it was there before. Two models with one name get two ids.
    pub fn add(&mut self, name: &str, kind: &str, fields: Map<String, Value>) -> (String, bool) {
        let same_way = |a: &Map<String, Value>, b: &Map<String, Value>| {
            let keep = |m: &Map<String, Value>| m.iter().filter(|(k, _)| k.as_str() != ABOUT).map(|(k, v)| (k.clone(), v.clone())).collect::<Map<String, Value>>();
            keep(a) == keep(b)
        };
        if let Some(same) = self.entries.iter().find(|e| e.kind == kind && same_way(&e.fields, &fields)) {
            return (same.id.clone(), true);
        }
        let base = format!("own-{}", slug(name));
        let mut id = base.clone();
        let mut n = 2;
        while self.id_taken(&id) || is_reserved(&id) {
            id = format!("{base}-{n}");
            n += 1;
        }
        self.entries.push(AddedEntry { id: id.clone(), name: name.trim().to_string(), kind: kind.to_string(), fields });
        (id, false)
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        self.entries.len() != before
    }

    fn to_bytes(&self) -> Vec<u8> {
        let rows: Vec<Value> = self.entries.iter().map(AddedEntry::to_value).chain(self.bad.iter().map(|b| b.raw.clone())).collect();
        let doc = json!({ "version": VERSION, "models": rows });
        let mut text = serde_json::to_string_pretty(&doc).unwrap_or_default();
        text.push('\n');
        text.into_bytes()
    }
}

/// Lower case letters, digits and single dashes, at most 40 characters; "model" when nothing is left.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() { out.push(c.to_ascii_lowercase()); }
        else if !out.is_empty() && !out.ends_with('-') { out.push('-'); }
    }
    let out: String = out.chars().take(40).collect();
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() { "model".to_string() } else { out }
}

/// A built-in id or the id of a downloadable model.
pub fn is_reserved(id: &str) -> bool {
    BUILT_IN_IDS.contains(&id) || super::built_in().entries.iter().any(|e| e.id == id)
}

pub fn is_valid_id(id: &str) -> bool {
    id.len() > 4
        && id.len() <= MAX_ID
        && id.starts_with("own-")
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !is_reserved(id)
}

pub fn path_in(dir: &Path) -> PathBuf { dir.join(FILE_NAME) }

/// Reads the list. `Err` is one plain line; the file is never touched here.
pub fn load(dir: &Path) -> Result<AddedList, String> {
    let path = path_in(dir);
    let bytes = match fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(AddedList::default()),
        Err(e) => return Err(format!("the added models list cannot be read: {e}; it is left as it is")),
    };
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Err("the added models list is empty; it is left as it is".to_string());
    }
    let broken = |why: String| format!("the added models list is broken ({why}); it is left as it is");
    let doc: Value = serde_json::from_slice(&bytes).map_err(|e| broken(e.to_string()))?;
    match doc.get("version").and_then(Value::as_u64) {
        Some(v) if v <= VERSION => {}
        _ => return Err(broken("unknown version".to_string())),
    }
    let rows = doc.get("models").and_then(Value::as_array).ok_or_else(|| broken("no models list".to_string()))?;
    let mut list = AddedList::default();
    for row in rows {
        let local = row.get("kind").and_then(Value::as_str).is_some_and(local_entry::is_local_kind);
        let parsed = AddedEntry::from_value(row).and_then(|e| match local_entry::check(&e.kind, &e.fields) {
            Err(why) if e.is_local() => Err(format!("the entry \"{}\" has a bad field: {why}", e.id)),
            _ => Ok(e),
        });
        let entry = match parsed {
            Ok(entry) => entry,
            Err(why) if local => {
                let line = format!("a local model in the added models list is skipped and kept as it is ({why})");
                list.bad.push(BadEntry { raw: row.clone(), line });
                continue;
            }
            Err(why) => return Err(broken(why)),
        };
        if list.id_taken(&entry.id) { return Err(broken(format!("the id \"{}\" is there twice", entry.id))); }
        list.entries.push(entry);
    }
    Ok(list)
}

/// For readers that only show or call models: a bad list reads as empty, with the one line on stderr.
/// A bad local entry is skipped with its own line and the good ones are kept.
pub fn load_or_empty(dir: &Path) -> AddedList {
    match load(dir) {
        Ok(list) => {
            for bad in &list.bad { eprintln!("[leko-core] {}", bad.line); }
            list
        }
        Err(line) => {
            eprintln!("[leko-core] {line}");
            AddedList::default()
        }
    }
}

/// Saves by a side file, a flush to disk and a rename, so a stop in the middle keeps the old file.
pub fn save(dir: &Path, list: &AddedList) -> Result<(), String> {
    let why = |e: std::io::Error| format!("the added models list cannot be saved: {e}");
    fs::create_dir_all(dir).map_err(why)?;
    let (path, side) = (path_in(dir), dir.join(format!(".{FILE_NAME}.tmp")));
    let written = File::create(&side).and_then(|mut f| f.write_all(&list.to_bytes()).and_then(|_| f.sync_all()));
    if let Err(e) = written.and_then(|_| fs::rename(&side, &path)) {
        let _ = fs::remove_file(&side);
        return Err(why(e));
    }
    if let Ok(d) = File::open(dir) { let _ = d.sync_all(); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("leko-added-list-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fields(model: &str) -> Map<String, Value> {
        json!({ "service": "openai", "model": model }).as_object().unwrap().clone()
    }

    #[test]
    fn a_broken_added_list_is_reported_and_left_alone() {
        let dir = temp("broken");
        let bad: [&[u8]; 6] = [b"", b"  \n", b"{\"version\":1,\"models\":[", b"[]", b"{\"version\":9,\"models\":[]}",
            b"{\"version\":1,\"models\":[{\"id\":\"claude\",\"name\":\"x\",\"kind\":\"key\"}]}"];
        for bytes in bad {
            fs::write(path_in(&dir), bytes).unwrap();
            let line = load(&dir).unwrap_err();
            assert!(!line.contains('\n') && line.contains("left as it is"), "{line}");
            assert_eq!(fs::read(path_in(&dir)).unwrap(), bytes, "the file is untouched");
            assert!(load_or_empty(&dir).entries.is_empty(), "readers see no added models");
            assert_eq!(fs::read(path_in(&dir)).unwrap(), bytes);
        }
        // A list that was good and has one bad character is not turned into an empty one by a read.
        let mut list = AddedList::default();
        list.add("Fast one", "key", fields("fast"));
        save(&dir, &list).unwrap();
        let mut text = fs::read(path_in(&dir)).unwrap();
        text.insert(5, b'~');
        fs::write(path_in(&dir), &text).unwrap();
        assert!(load(&dir).is_err());
        assert_eq!(fs::read(path_in(&dir)).unwrap(), text);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_list_is_saved_by_side_file_and_rename_and_reads_back() {
        let dir = temp("save");
        assert_eq!(load(&dir).unwrap(), AddedList::default(), "a missing file is an empty list");
        let mut list = AddedList::default();
        let (id, again) = list.add("Claude", "key", fields("one"));
        assert_eq!((id.as_str(), again), ("own-claude", false), "a built-in name never becomes a built-in id");
        assert_eq!(list.add("Claude", "key", fields("one")), ("own-claude".to_string(), true));
        assert_eq!(list.add("Claude", "key", fields("two")).0, "own-claude-2");
        save(&dir, &list).unwrap();
        assert_eq!(load(&dir).unwrap(), list);
        let names: Vec<String> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        assert_eq!(names, vec![FILE_NAME.to_string()], "no side file is left");
        assert!(list.remove("own-claude") && !list.remove("own-claude"));
        assert_eq!(list.entries.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_bad_local_entry_is_named_and_the_rest_still_load() {
        let dir = temp("local");
        let hub = json!({ "repo": "ggml-org/SmolLM3-3B-GGUF", "revision": "89abcdef0123456789abcdef0123456789abcdef", "file": "m.gguf", "bytes": 5, "sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef" });
        let mut good_hub = AddedList::default();
        good_hub.add("Small", "hub", hub.as_object().unwrap().clone());
        good_hub.add("Mine", "file", json!({ "path": "/data/x/mine.gguf" }).as_object().unwrap().clone());
        good_hub.add("Fast one", "key", fields("fast"));
        save(&dir, &good_hub).unwrap();
        assert_eq!(load(&dir).unwrap(), good_hub, "entries saved by the first contract and the local ones read back");
        // One local entry with a bad commit sits between good ones, plus an extra key that is kept.
        let mut doc: Value = serde_json::from_slice(&fs::read(path_in(&dir)).unwrap()).unwrap();
        let bad = json!({ "id": "own-broken", "name": "Broken", "kind": "hub", "repo": "a/b", "revision": "main", "file": "m.gguf", "bytes": 5, "sha256": "x", "future": [1, 2] });
        doc["models"].as_array_mut().unwrap().insert(1, bad.clone());
        fs::write(path_in(&dir), serde_json::to_vec(&doc).unwrap()).unwrap();
        let list = load(&dir).unwrap();
        assert_eq!(list.entries.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["own-small", "own-mine", "own-fast-one"], "the good ones load, key models too");
        assert_eq!(list.bad.len(), 1);
        assert!(list.bad[0].line.contains("own-broken") && list.bad[0].line.contains("revision") && !list.bad[0].line.contains('\n'), "{}", list.bad[0].line);
        assert_eq!(load_or_empty(&dir).entries.len(), 3);
        // Saving again keeps the bad entry exactly as it was, and a new model never takes its id.
        let mut next = list.clone();
        assert_eq!(next.add("Broken", "file", json!({ "path": "/x/y.gguf" }).as_object().unwrap().clone()).0, "own-broken-2");
        save(&dir, &next).unwrap();
        let again: Value = serde_json::from_slice(&fs::read(path_in(&dir)).unwrap()).unwrap();
        assert!(again["models"].as_array().unwrap().contains(&bad), "the bad entry is kept as it was");
        // A bad entry of a cloud kind still refuses the whole list.
        fs::write(path_in(&dir), br#"{"version":1,"models":[{"id":"own-k","name":"K","kind":"key"},{"id":"nope","name":"N","kind":"key"}]}"#).unwrap();
        assert!(load(&dir).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_entry_without_the_new_facts_still_loads_and_keeps_its_other_fields() {
        let dir = temp("about");
        let old = json!({ "id": "own-old", "name": "Old", "kind": "hub", "repo": "ggml-org/SmolLM3-3B-GGUF", "revision": "89abcdef0123456789abcdef0123456789abcdef", "file": "m.gguf", "bytes": 5, "sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef", "future": 1 });
        fs::write(path_in(&dir), serde_json::to_vec(&json!({ "version": 1, "models": [old] })).unwrap()).unwrap();
        let mut list = load(&dir).unwrap();
        assert_eq!((list.entries.len(), list.entries[0].fields.get(ABOUT), list.entries[0].fields.get("future")), (1, None, Some(&json!(1))));
        assert_eq!(list.entries[0].text("file"), Some("m.gguf"));
        // The same model added again with facts is still "already there", and facts are written with the entry.
        let mut again = list.entries[0].fields.clone();
        again.insert(ABOUT.into(), json!({ "maker": "Qwen", "license": "apache-2.0" }));
        assert_eq!(list.add("Old", "hub", again.clone()), ("own-old".to_string(), true));
        list.entries[0].fields = again;
        save(&dir, &list).unwrap();
        let back = load(&dir).unwrap();
        assert_eq!(back.entries[0].fields.get(ABOUT).and_then(|a| a.get("maker")), Some(&json!("Qwen")));
        assert_eq!(back.entries[0].text("file"), Some("m.gguf"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ids_are_plain_and_never_a_built_in_or_a_catalog_id() {
        assert_eq!(slug("  GPT 4o / Mini!! "), "gpt-4o-mini");
        assert_eq!(slug("!!!"), "model");
        assert!(is_valid_id("own-gpt-4o") && !is_valid_id("claude") && !is_valid_id("own-A") && !is_valid_id("own-a b"));
        assert!(!is_valid_id("own-") && !is_valid_id(&format!("own-{}", "a".repeat(80))));
        for entry in &super::super::built_in().entries { assert!(!is_valid_id(&entry.id)); }
    }
}
