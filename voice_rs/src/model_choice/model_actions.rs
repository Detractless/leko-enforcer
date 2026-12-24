//! What the Models page asks of the voice service, in plain words: `check_models`,
//! `hide_model_<id>`, `show_model_<id>` and `connect_model_<id>`. Every word saves through the one
//! rename writer, keeps every other key and ends with a fresh `modelList`. A tool that signed the
//! user out goes back to `connect` here too.

use std::path::Path;

use serde_json::{json, Value};

use super::chosen_model::{load, read_object, save, write_key};
use super::model_list::{self as list, ids_of, shown_ready, Entry, HIDDEN, MODELS, SIGNED_OUT};
use super::model_setup::open_page;
use super::model_tools::find_tool;

/// True for the words this file handles.
pub fn is_action(word: &str) -> bool {
    word == "check_models" || ["hide_model_", "show_model_", "connect_model_"].iter().any(|p| word.starts_with(p))
}

/// The phrases a tool prints when the user is signed out. Anything else is another failure.
const SIGNED_OUT_PHRASES: [&str; 7] = [
    "not logged in",
    "not signed in",
    "please log in",
    "please sign in",
    "please run /login",
    "login required",
    "authentication required",
];

/// True when `text` says the user is signed out.
pub fn says_signed_out(text: &str) -> bool {
    let lower = text.to_lowercase();
    SIGNED_OUT_PHRASES.iter().any(|p| lower.contains(p))
}

fn known(id: &str) -> bool {
    MODELS.iter().any(|(m, _, _)| *m == id)
}

fn save_list(path: &Path, key: &str, ids: &[String]) {
    if let Err(why) = write_key(path, key, json!(ids)) {
        eprintln!("[leko-voice] model: {} was not saved: {why}", path.display());
    }
}

fn hidden_of(path: &Path) -> Vec<String> {
    read_object(path).map(|c| ids_of(&c, HIDDEN)).unwrap_or_default()
}

/// Moves the pick to the first shown ready model when the picked one is not among them.
fn keep_pick(path: &Path, entries: &[Entry]) {
    let shown = shown_ready(entries, &hidden_of(path));
    if let Some(first) = shown.first() {
        if !shown.contains(&load(path)) {
            let _ = save(path, first);
        }
    }
}

fn hide(path: &Path, id: &str, entries: &[Entry]) {
    let before = hidden_of(path);
    let mut hidden = before.clone();
    if !hidden.iter().any(|h| h == id) {
        hidden.push(id.to_string());
    }
    if !shown_ready(entries, &hidden).is_empty() || shown_ready(entries, &before).is_empty() {
        save_list(path, HIDDEN, &hidden);
    } else {
        eprintln!("[leko-voice] model: {id} is the last shown model, it stays on");
    }
}

fn connect(path: &Path, dir: &Path, look: &dyn Fn(&str) -> bool, id: &str) {
    let mut signed = read_object(path).map(|c| ids_of(&c, SIGNED_OUT)).unwrap_or_default();
    if signed.iter().any(|s| s == id) {
        open_page(id);
        signed.retain(|s| s != id);
        save_list(path, SIGNED_OUT, &signed);
        list::refresh_with(path, dir, look);
    } else if list::refresh_with(path, dir, look).iter().find(|e| e.id == id).is_some_and(|e| e.state != "ready") {
        open_page(id);
    }
}

/// Carries out one word with the folder and the tool search given. Returns false for a word that
/// is not one of the four.
pub fn apply_with(word: &str, path: &Path, dir: &Path, look: &dyn Fn(&str) -> bool) -> bool {
    if word == "check_models" {
        list::refresh_with(path, dir, look);
        return true;
    }
    let Some((verb, id)) = ["hide", "show", "connect"].iter().find_map(|v| Some((*v, word.strip_prefix(&format!("{v}_model_"))?))) else { return false };
    if !known(id) || (verb == "connect" && id == "instant") {
        eprintln!("[leko-voice] model: {id:?} is not in the list, nothing changes");
        return true;
    }
    if !list::config_ok(path) {
        return true;
    }
    match verb {
        "hide" => {
            let entries = list::refresh_with(path, dir, look);
            hide(path, id, &entries);
            keep_pick(path, &entries);
        }
        "show" => {
            let mut hidden = hidden_of(path);
            hidden.retain(|h| h != id);
            save_list(path, HIDDEN, &hidden);
        }
        _ => connect(path, dir, look, id),
    }
    let entries = list::refresh_with(path, dir, look);
    keep_pick(path, &entries);
    true
}

/// `apply_with` for the real folder and the real tool search.
pub fn apply(word: &str, path: &Path) -> bool {
    apply_with(word, path, &list::device_dir(), &|tool| find_tool(tool).is_some())
}

/// A tool answered that the user is signed out: it goes to `connect` and the pick moves.
pub fn signed_out(path: &Path, tool: &str) {
    if !known(tool) || !list::config_ok(path) {
        return;
    }
    let mut signed = read_object(path).map(|c| ids_of(&c, SIGNED_OUT)).unwrap_or_default();
    if !signed.iter().any(|s| s == tool) {
        signed.push(tool.to_string());
    }
    save_list(path, SIGNED_OUT, &signed);
    let entries = list::refresh(path);
    keep_pick(path, &entries);
}

/// The saved list as json, for a quick look (tests).
pub fn saved_list(path: &Path) -> Value {
    read_object(path).and_then(|c| c.get(list::KEY).cloned()).unwrap_or(Value::Null)
}
