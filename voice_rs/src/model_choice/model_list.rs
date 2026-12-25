//! The list of models the Models page shows, kept in `pill-config.json` as the ordered key
//! `modelList`. Each entry has an id, a name, a group (`device` or `tool`) and a state: `ready`,
//! `missing` (an on-device model whose files are not on this Mac) or `connect` (a tool that is not
//! found, or one that signed the user out). The bar never guesses a state; it reads this list.
//! The on-device check reads files only: it starts no worker and loads no model.

use std::path::{Path, PathBuf};

use leko_glide::{validate_model_dir_for, ExecutionProvider};
use serde_json::{json, Value};

use super::chosen_model::{read_object, write_key};
use super::downloads::add_models::{ListExtras, ADD_KEY};
use super::model_tools::{self, find_tool};
use super::removal::removed_list;

pub const KEY: &str = "modelList";
pub const HIDDEN: &str = "hiddenModels";
/// True when llama.cpp is on this Mac, so a local model can run.
pub const LOCAL_KEY: &str = "localRunner";
/// Tools the user was signed out of; they show `connect` until set up again.
pub const SIGNED_OUT: &str = "modelSignedOut";
/// The on-device models, then the tools, in the order the page and the bar show them.
pub const MODELS: [(&str, &str, &str); 4] = [
    ("instant", "Instant", "device"),
    ("claude", "Claude", "tool"),
    ("gemini", "Gemini", "tool"),
    ("codex", "Codex", "tool"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub state: &'static str,
}

/// True when the folder passes the engine's own file check. A missing, empty or half filled folder
/// does not. Nothing is started and nothing is loaded.
pub fn device_ready(dir: &Path) -> bool {
    validate_model_dir_for(dir, None, true, ExecutionProvider::Cpu).is_ok()
}

/// The folder of the on-device model.
pub fn device_dir() -> PathBuf {
    leko_glide::resolve_model_dir(None).unwrap_or_default()
}

/// The saved ids of one string list key.
pub fn ids_of(cfg: &Value, key: &str) -> Vec<String> {
    cfg.get(key).and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// Every model with its state. `look` says whether a tool's command is found; a signed out tool is
/// `connect` even when it is found.
pub fn build(dir: &Path, look: &dyn Fn(&str) -> bool, signed_out: &[String]) -> Vec<Entry> {
    MODELS.iter().map(|&(id, name, group)| {
        let state = match group {
            "device" => if device_ready(dir) { "ready" } else { "missing" },
            _ => if look(id) && !signed_out.iter().any(|s| s == id) { "ready" } else { "connect" },
        };
        Entry { id, name, group, state }
    }).collect()
}

pub fn to_json(entries: &[Entry]) -> Value {
    Value::Array(entries.iter().map(|e| json!({ "id": e.id, "name": e.name, "group": e.group, "state": e.state })).collect())
}

/// False, with one plain line that names the file, when the file exists but is empty or broken.
/// A missing file is fine: it is created by the first write.
pub fn config_ok(path: &Path) -> bool {
    if path.exists() && read_object(path).is_none() {
        eprintln!("[leko-voice] model: {} is empty or cannot be read, left as it is", path.display());
        return false;
    }
    true
}

/// Looks at every model again, saves `modelTools` and `modelList` by temp file and rename (every
/// other key stays) and returns the list. A broken file is left alone.
pub fn refresh_with(path: &Path, dir: &Path, look: &dyn Fn(&str) -> bool) -> Vec<Entry> {
    refresh_with_extras(path, dir, look, &ListExtras::live())
}

/// `refresh_with` that also saves the listed models that can be downloaded: their rows in
/// `modelList` (after Instant) and the key `addModels` (written when it has entries or the file
/// already holds the key).
pub fn refresh_with_extras(path: &Path, dir: &Path, look: &dyn Fn(&str) -> bool, extras: &ListExtras) -> Vec<Entry> {
    let signed_out = read_object(path).map(|c| ids_of(&c, SIGNED_OUT)).unwrap_or_default();
    let removed = removed_list::read(path);
    let entries = removed_list::drop_removed(build(dir, look, &signed_out), &removed);
    let mut extras = extras.clone();
    extras.add.extend(removed_list::offers(&removed));
    extras.tail = super::add_model::added_rows::rows_with(path, &extras.loading);
    let extras = &extras;
    if config_ok(path) {
        let tools = model_tools::found_with(&|t| look(t));
        let has_add = read_object(path).is_some_and(|c| c.get(ADD_KEY).is_some());
        let mut saved = write_key(path, model_tools::KEY, json!(tools)).and_then(|()| write_key(path, KEY, extras.merged(to_json(&entries))));
        // The Add model page reads this to say "Needs llama.cpp".
        if saved.is_ok() {
            saved = write_key(path, LOCAL_KEY, json!(super::local_runner::llama_found()));
        }
        if saved.is_ok() && (has_add || !extras.add.is_empty()) { saved = write_key(path, ADD_KEY, Value::Array(extras.add.clone())); }
        if let Err(why) = saved {
            eprintln!("[leko-voice] model: {} was not saved: {why}", path.display());
        }
    }
    entries
}

/// `refresh_with` for the real folder and the real tool search.
pub fn refresh(path: &Path) -> Vec<Entry> {
    refresh_with(path, &super::picked_model::here().instant_dir, &|tool| find_tool(tool).is_some())
}

/// The ids of the models that are ready and not hidden, in list order.
pub fn shown_ready(entries: &[Entry], hidden: &[String]) -> Vec<&'static str> {
    entries.iter().filter(|e| e.state == "ready" && !hidden.iter().any(|h| h == e.id)).map(|e| e.id).collect()
}

/// The saved list as the settings file holds it, or None when the file has no `modelList` yet.
fn saved(path: &Path) -> Option<(Vec<(String, String)>, Vec<String>)> {
    let cfg = read_object(path)?;
    let list = cfg.get(KEY)?.as_array()?;
    let pairs = list.iter().filter_map(|e| Some((e.get("id")?.as_str()?.to_string(), e.get("state")?.as_str()?.to_string()))).collect();
    Some((pairs, ids_of(&cfg, HIDDEN)))
}

/// True when the saved list says no model is ready (and not hidden). An older file with no list
/// says false, so nothing changes for it.
pub fn none_ready(path: &Path) -> bool {
    saved(path).is_some_and(|(list, hidden)| !list.iter().any(|(id, state)| state == "ready" && !hidden.contains(id)))
}

/// True when the saved list says the on-device model is not ready. A removed Instant has no row, so
/// its files in `dir` are looked at: it stays the fall-back while they are ready.
pub fn device_missing(path: &Path, dir: &Path) -> bool {
    let row = saved(path).is_some_and(|(list, _)| list.iter().any(|(id, state)| id == "instant" && state != "ready"));
    row || (removed_list::read(path).iter().any(|r| r == "instant") && !device_ready(dir))
}

/// The one plain reply for a turn that needs the on-device model while none is ready.
pub const NEEDS_MODEL: &str = "That needs a local model. Open Models to get one.";

/// For a spoken message: the one `models_needed` event when no model is ready, else None.
pub fn spoken_gate(path: &Path) -> Option<Value> {
    none_ready(path).then(|| json!({ "type": "models_needed" }))
}
