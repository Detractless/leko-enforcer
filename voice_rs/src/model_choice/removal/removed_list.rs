//! The key `removedModels` in `pill-config.json`: the built-in models (Instant, Claude, Gemini,
//! Codex) the user took off the list. A downloaded model needs no key, its row follows its folder.
//! Reading never writes: a missing or odd key is an empty list, so an older file shows every model.

use std::path::Path;

use serde_json::{json, Value};

use crate::model_choice::chosen_model::{read_object, write_key};
use crate::model_choice::model_list::{ids_of, Entry, MODELS};

pub const KEY: &str = "removedModels";

/// The saved removed ids; empty for a missing, broken or older file.
pub fn read(path: &Path) -> Vec<String> {
    read_object(path).map(|c| ids_of(&c, KEY)).unwrap_or_default()
}

/// True for one of the four built-in ids.
pub fn is_built_in(id: &str) -> bool {
    MODELS.iter().any(|(m, _, _)| *m == id)
}

/// The list without the removed built-in models.
pub fn drop_removed(entries: Vec<Entry>, removed: &[String]) -> Vec<Entry> {
    entries.into_iter().filter(|e| !removed.iter().any(|r| r == e.id)).collect()
}

/// The Add model entries (id and name) for the removed built-in models, in their fixed order.
pub fn offers(removed: &[String]) -> Vec<Value> {
    MODELS.iter().filter(|(id, _, _)| removed.iter().any(|r| r == id)).map(|(id, name, _)| json!({ "id": id, "name": name })).collect()
}

/// Saves the list through the one rename writer; every other key stays.
pub fn save(path: &Path, ids: &[String]) -> Result<(), String> {
    write_key(path, KEY, json!(ids))
}
