//! What the Models page asks of the voice service, in plain words: `check_models`,
//! `hide_model_<id>`, `show_model_<id>` and `connect_model_<id>`. Every word saves through the one
//! rename writer, keeps every other key and ends with a fresh `modelList`. A tool that signed the
//! user out goes back to `connect` here too.

use std::path::Path;

use serde_json::{json, Value};

use super::chosen_model::{read_object, save, write_key, KEY, NAMES};
use super::model_list::{self as list, ids_of, shown_ready, Entry, HIDDEN, MODELS, SIGNED_OUT};
use super::model_setup::open_page;
use super::model_tools::find_tool;
use super::picked_model::{here, load_id, ready_added, ready_own, set_wanted, Where};

/// True for the words this file handles.
pub fn is_action(word: &str) -> bool {
    word == "check_models" || ["hide_model_", "show_model_", "connect_model_", "remove_model_"].iter().any(|p| word.starts_with(p))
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

/// The listed models that are ready and shown (the ones that were added): downloaded ones, then
/// the cloud models and tools the user added.
fn added_ids(path: &Path, place: &Where) -> Vec<String> {
    read_object(path).map(|c| ready_added(&c, place).into_iter().map(|a| a.id).chain(ready_own(&c)).collect()).unwrap_or_default()
}

/// The ids of every model that is ready and not hidden, built-in or added, in list order.
fn shown_ids(path: &Path, entries: &[Entry], place: &Where) -> Vec<String> {
    let (built, added) = (shown_ready(entries, &hidden_of(path)), added_ids(path, place));
    let rows: Vec<String> = read_object(path).map(|c| c.get(list::KEY).and_then(Value::as_array).map(|a| a.iter().filter_map(|r| r["id"].as_str().map(str::to_string)).collect()).unwrap_or_default()).unwrap_or_default();
    let mut ids: Vec<String> = rows.into_iter().filter(|id| built.contains(&id.as_str()) || added.contains(id)).collect();
    ids.extend(built.iter().map(|b| b.to_string()).chain(added).filter(|id| !ids.contains(id)).collect::<Vec<_>>());
    ids
}

/// Moves the pick to the first shown ready model when the picked one is not among them. A pick on
/// an added model is read as that model, so it stays where it is when another model changes. The
/// runner of a local model follows a pick that moved.
pub fn keep_pick_in(path: &Path, entries: &[Entry], place: &Where) {
    let shown = shown_ids(path, entries, place);
    let Some(first) = shown.first() else { return };
    if shown.contains(&load_id(path)) {
        return;
    }
    let saved = if NAMES.contains(&first.as_str()) { save(path, first) } else { write_key(path, KEY, json!(first)) };
    if saved.is_ok() {
        set_wanted(read_object(path).and_then(|c| ready_added(&c, place).into_iter().find(|a| &a.id == first)).map(|a| a.dir));
        super::local_runner::follow(path);
    }
}

fn keep_pick(path: &Path, entries: &[Entry]) {
    keep_pick_in(path, entries, &here());
}

fn hide(path: &Path, id: &str, entries: &[Entry]) {
    let before = hidden_of(path);
    let mut hidden = before.clone();
    if !hidden.iter().any(|h| h == id) {
        hidden.push(id.to_string());
    }
    let place = here();
    let count = |hidden: &[String]| shown_ready(entries, hidden).len() + added_ids(path, &place).iter().filter(|a| !hidden.contains(a)).count();
    if count(&hidden) > 0 || count(&before) == 0 {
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
