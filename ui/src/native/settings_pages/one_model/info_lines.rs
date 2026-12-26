//! The facts on a model's page, as plain words with no drawing: a short description (at most three
//! lines) and then one label and value for each fact that is known. A fact that is not known is
//! left out, never guessed. A Hugging Face model, a file on this Mac, Instant and a cloud model
//! each show what is true of them, so every kind and state is checked in a fast test.

use super::super::model_rows::fit_name;
use crate::native::model_strip::model_states::{Entry, ModelChoice, State, Via};
use crate::native::model_strip::strip_lists::StripLists;
use super::side_facts::BY_LINE;
use crate::corner_column::page_width::WIDE_W;
use crate::native::model_strip::strip_sizes::{name_width, BAR_W, BUTTON_PAD, ROWS_X};

/// How wide a line of a wide page (Browse or one model) may be: the 420 wide rows less the padding on both sides.
pub fn line_room() -> f64 { WIDE_W - 2.0 * ROWS_X - 2.0 * BUTTON_PAD }

/// The same for the pages that keep the 348 bar (Add and Form).
pub fn narrow_room() -> f64 { BAR_W - 2.0 * ROWS_X - 2.0 * BUTTON_PAD }

/// One fact: its label and its value. A description line has no label.
pub type Fact = (String, String);

/// A description takes at most this many lines.
pub const DESC_LINES: usize = 3;

/// "1.9 GB" or "320 MB" from a byte count; nothing when the size is not known.
pub fn size_text(bytes: u64) -> String {
    match bytes { 0 => String::new(), b if b >= 1_000_000_000 => format!("{:.1} GB", b as f64 / 1e9), b => format!("{} MB", (b / 1_000_000).max(1)) }
}

/// The company a cloud model's messages go to: the one its service names, else the built-in tool's
/// maker. A service "other" shows the host of its address (sent as the service); a command-line
/// tool of the user's own has no known company, so none is named.
fn company_of(e: &Entry) -> String {
    let own = e.about.service.trim().to_lowercase();
    match (own.as_str(), e.id.as_str()) {
        ("openai", _) | (_, "codex") => "OpenAI".to_string(),
        ("anthropic", _) | (_, "claude") => "Anthropic".to_string(),
        ("google", _) | ("gemini", _) | (_, "gemini") => "Google".to_string(),
        ("openrouter", _) => "OpenRouter".to_string(),
        ("" | "other", _) => String::new(),
        _ => e.about.service.clone(),
    }
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// "2025-05-05" as "May 5, 2025"; a date in another form is shown as it came.
pub fn date_text(since: &str) -> String {
    let day = since.get(..10).unwrap_or(since);
    let mut p = day.split('-').map(|n| n.parse::<usize>().ok());
    match (p.next().flatten(), p.next().flatten(), p.next().flatten()) {
        (Some(y), Some(m @ 1..=12), Some(d @ 1..=31)) => format!("{} {d}, {y}", MONTHS[m - 1]),
        _ => since.to_string(),
    }
}

/// A license as people write it: "apache-2.0" is "Apache 2.0", "mit" is "MIT"; one not known is
/// shown as it came; "other" says nothing, so it is left out.
pub fn license_text(license: &str) -> String {
    let l = license.trim();
    match l.to_ascii_lowercase().as_str() {
        "other" | "unknown" | "" => String::new(),
        "apache-2.0" => "Apache 2.0".into(), "mit" => "MIT".into(), "gpl-3.0" => "GPL 3.0".into(), "lgpl-3.0" => "LGPL 3.0".into(),
        "bsd-3-clause" => "BSD 3-Clause".into(), "bsd-2-clause" => "BSD 2-Clause".into(), "cc-by-4.0" => "CC BY 4.0".into(),
        "cc-by-nc-4.0" => "CC BY-NC 4.0".into(), "cc-by-sa-4.0" => "CC BY-SA 4.0".into(), "mpl-2.0" => "MPL 2.0".into(), "unlicense" => "Unlicense".into(),
        _ => l.to_string(),
    }
}

/// `text` as at most `max` lines that each fit `room`; a text that is longer ends in dots.
fn wrap(text: &str, room: f64, max: usize) -> Vec<String> {
    let (mut lines, mut line) = (Vec::<String>::new(), String::new());
    let words: Vec<&str> = text.split_whitespace().collect();
    for (at, word) in words.iter().enumerate() {
        let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if name_width(&next) <= room || line.is_empty() { line = next; continue; }
        if lines.len() + 1 == max { return [lines, vec![fit_name(&format!("{line} {}", words[at..].join(" ")), room)]].concat(); }
        lines.push(std::mem::replace(&mut line, word.to_string()));
    }
    if !line.is_empty() { lines.push(fit_name(&line, room)); }
    lines
}

/// The state words of `entry`. A download in progress reads "Downloading" even before the written list says so.
fn state_text(entry: &Entry, choice: &ModelChoice) -> &'static str {
    let busy = entry.state == State::Loading || choice.fetch.percent(&entry.id).is_some();
    match entry.state {
        _ if busy => "Downloading",
        State::Ready => "Ready",
        State::Missing if entry.device => "Not downloaded",
        State::Missing | State::Connect => "Not set up",
        State::Loading => "Downloading",
    }
}

/// The facts of `entry`, top to bottom. A `candidate` is a model not added yet (it has no state);
/// `fits` is false for one this Mac cannot take, so its size does not say it fits.
pub fn facts(entry: &Entry, choice: &ModelChoice, candidate: bool) -> Vec<Fact> { facts_for(entry, choice, candidate, true) }

pub fn facts_for(entry: &Entry, choice: &ModelChoice, candidate: bool, _fits: bool) -> Vec<Fact> {
    let a = &entry.about;
    let mut out: Vec<Fact> = wrap(&a.description, line_room(), DESC_LINES).into_iter().map(|l| (String::new(), l)).collect();
    // A Hugging Face model: one grey line (the maker and "Local") before the description, then cells.
    let hub = entry.device && !a.repo.is_empty();
    if hub { out.insert(0, (BY_LINE.to_string(), if a.maker.trim().is_empty() { "Local".to_string() } else { format!("{}, Local", a.maker) })); }
    let mut put = |label: &str, value: String| if !value.trim().is_empty() { out.push((label.to_string(), value)); };
    let kind = match (entry.device, entry.via) { (_, Via::Key) => "Cloud via API key", (true, _) => "Local", _ => "Cloud via CLI" };
    if hub {
        if !candidate { put("State", state_text(entry, choice).to_string()); }
        put("Size", size_text(a.bytes));
        put("Upload date", date_text(&a.since));
        put("License", license_text(&a.license));
        if a.tested { put("Leko", "Tested with Leko".to_string()); }
        return out;
    } else if entry.device && !a.path.is_empty() {
        let path = std::path::Path::new(&a.path);
        put("File", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
        put("Folder", path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default());
    } else if entry.device {
        put("Comes with", "Leko".to_string());
    } else if !entry.device {
        // A cloud model: one grey line ("Cloud via CLI"), the description, then State and where messages go side by side.
        drop(put);
        out.insert(0, (BY_LINE.to_string(), kind.to_string()));
        if !candidate { out.push(("State".to_string(), state_text(entry, choice).to_string())); }
        let company = company_of(entry);
        if !company.trim().is_empty() { out.push(("Messages go to".to_string(), company)); }
        return out;
    }
    put("Type", kind.to_string());
    if !candidate { put("State", state_text(entry, choice).to_string()); }
    out
}

impl StripLists {
    /// All facts of the page now shown, and last the reason an add failed, if one did.
    pub fn fact_list(&self) -> Vec<Fact> {
        let Some(e) = self.one_entry() else { return Vec::new() };
        let fits = self.one.cand.as_ref().is_none_or(|c| c.block == 0);
        let mut list = facts_for(&e, &self.config, self.one.cand.is_some(), fits);
        if !self.one.error.is_empty() { list.push(("Not added".to_string(), fit_name(&self.one.error, line_room() - 142.0))); }
        list
    }

    /// Fact `i` of the page now shown; empty when the model is gone.
    pub fn fact(&self, i: usize) -> Fact { self.fact_list().into_iter().nth(i).unwrap_or_default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::model_states::Model;
    use crate::native::settings_pages::one_model::fixtures::{mixed, models_page};
    use crate::native::settings_pages::page_rows::{Action, PageRow};
    use serde_json::json;

    fn get<'a>(list: &'a [Fact], label: &str) -> Option<&'a str> { list.iter().find(|f| f.0 == label).map(|f| f.1.as_str()) }

    fn hub_row_at(path: &str) -> ModelChoice { hub_row_with(json!({ "maker": "Qwen", "since": "2025-04-28" }), path) }

    fn hub_row(about: serde_json::Value) -> ModelChoice { hub_row_with(about, "/m/own-qwen/q.gguf") }

    fn hub_row_with(about: serde_json::Value, path: &str) -> ModelChoice {
        let row = json!({ "id": "own-qwen", "name": "Qwen3 4B", "group": "tool", "kind": "hub", "state": "ready", "repo": "Qwen/Qwen3-4B-GGUF",
            "file": "q.gguf", "bytes": 2_497_280_256u64, "path": path, "about": about });
        ModelChoice::from_value(&json!({ "modelList": [{ "id": "instant", "name": "Instant", "group": "device", "state": "ready" }, row] }))
    }

    #[test]
    fn a_hugging_face_model_shows_side_by_side_facts_with_upload_date_and_no_file_name() {
        let about = json!({ "maker": "Qwen", "author": "unsloth", "since": "2025-04-28", "license": "Apache 2.0", "description": "A small chat model that is quick on a laptop and good at short answers." });
        let choice = hub_row(about);
        let entry = choice.entries().into_iter().find(|e| e.id == "own-qwen").unwrap();
        let list = facts(&entry, &choice, false);
        assert_eq!(list[0], ("Made by".to_string(), "Qwen, Local".to_string()), "one grey line with the maker and Local comes first");
        assert!(list[1].0.is_empty() && list[1].1.starts_with("A small chat model"), "then the description, with no label");
        for (label, value) in [("State", "Ready"), ("Size", "2.5 GB"), ("Upload date", "April 28, 2025"), ("License", "Apache 2.0")] {
            assert_eq!(get(&list, label), Some(value), "{label}");
        }
        for gone in ["Name", "File", "File by", "On Hugging Face since", "Type"] { assert_eq!(get(&list, gone), None, "{gone} is not a fact"); }
        assert!(list.iter().all(|f| f.1 != "q.gguf"), "no file name is shown");
        assert_eq!(get(&list, "Leko"), None, "an untested model does not say it was tested");
        let tested = hub_row(json!({ "maker": "Qwen", "since": "2025-04-28", "license": "mit", "tested": true }));
        let t = facts(&tested.entries().into_iter().find(|e| e.id == "own-qwen").unwrap(), &tested, true);
        assert_eq!(t.iter().filter(|f| super::super::side_facts::is_cell(&f.0)).map(|f| f.0.as_str()).collect::<Vec<_>>(), ["Size", "Upload date", "License", "Leko"], "a candidate has no state; the tested one is the fourth fact");
        assert_eq!(get(&t, "Leko"), Some("Tested with Leko"));
        assert_eq!((date_text("2025-05-05"), license_text("other"), license_text("mit"), date_text("soon")), ("May 5, 2025".to_string(), String::new(), "MIT".to_string(), "soon".to_string()));
        // Through the page: a button for the Hugging Face page and one for Finder, then Remove, and each does its one thing.
        let mut c = models_page(choice);
        assert!(c.thread.menu.lists.open_one(1));
        assert!(!c.thread.menu.lists.page_rows().contains(&PageRow::Button(Action::Reveal)), "the file is not at that place, so there is nothing to show");
        let file = std::env::temp_dir().join(format!("leko-qwen-{}.gguf", std::process::id()));
        std::fs::write(&file, b"x").unwrap();
        let path = file.to_string_lossy().to_string();
        let mut c = models_page(hub_row_at(&path));
        assert!(c.thread.menu.lists.open_one(1));
        let rows = c.thread.menu.lists.page_rows();
        let items: Vec<_> = rows.iter().filter_map(|r| if let PageRow::Button(a) = r { Some(*a) } else { None }).collect();
        assert_eq!(items, [Action::OpenPage, Action::Reveal, Action::Remove]);
        let w = crate::native::settings_pages::page_sizes::pills_w(&rows);
        assert!(w <= crate::native::model_strip::strip_sizes::BAR_W, "three pills fit the bar: {w}");
        c.menu_row(0, 10.0);
        c.menu_row(1, 11.0);
        let opened = super::super::link_open::take_opened();
        assert!(opened.contains(&vec!["https://huggingface.co/Qwen/Qwen3-4B-GGUF".to_string()]), "{opened:?}");
        assert!(opened.contains(&vec!["-R".to_string(), path]), "{opened:?}");
        let _ = std::fs::remove_file(&file);
        assert!(c.take_posts().is_empty(), "opening a link sends no word");
    }

    #[test]
    fn a_downloaded_and_a_cloud_model_each_show_their_own_facts() {
        // A downloaded model shows State, Size and Upload date, with its three buttons.
        let down = hub_row_at("/m/own-qwen/q.gguf");
        let list = facts(&down.entries().into_iter().find(|e| e.id == "own-qwen").unwrap(), &down, false);
        assert_eq!([get(&list, "State"), get(&list, "Size"), get(&list, "Upload date")], [Some("Ready"), Some("2.5 GB"), Some("April 28, 2025")]);
        let choice = mixed();
        let of = |id: &str| facts(&choice.entries().into_iter().find(|e| e.id == id).unwrap(), &choice, false);
        let claude = of("claude");
        assert_eq!(claude[0], ("Made by".to_string(), "Cloud via CLI".to_string()), "the grey line comes first");
        assert_eq!((get(&claude, "Messages go to"), get(&claude, "State")), (Some("Anthropic"), Some("Ready")));
        for gone in ["Company", "Way in", "Type", "Model"] { assert_eq!(get(&claude, gone), None, "{gone} is not a fact"); }
        let at = claude.iter().position(|f| f.0 == "State").unwrap();
        assert_eq!((claude[at + 1].0.as_str(), super::super::side_facts::run_len(&claude, at)), ("Messages go to", 2), "State and Messages go to share one row");
        let mut c = models_page(mixed());
        assert!(c.thread.menu.lists.open_one(1));
        let rows = c.thread.menu.lists.page_rows();
        assert_eq!(rows.iter().filter(|r| matches!(r, PageRow::Facts(_))).count(), 1);
        assert_eq!(rows.last(), Some(&PageRow::Button(Action::Remove)), "Remove ends the page");
        assert_eq!(get(&of("gemini"), "State"), Some("Not set up"), "a tool that is not set up is never Ready");
        // A model reached by a key says so, names its service, and no fact holds a key.
        let row = json!({ "id": "own-gpt", "name": "My GPT", "group": "tool", "kind": "key", "state": "ready", "service": "openai" });
        let key = ModelChoice::from_value(&json!({ "modelList": [row] }));
        let list = facts(&key.entries()[0], &key, false);
        assert_eq!((list[0].1.as_str(), get(&list, "Messages go to")), ("Cloud via API key", Some("OpenAI")));
        assert!(list.iter().all(|f| !f.1.contains("sk-") && !f.1.to_lowercase().contains("nothing leaves")), "{list:?}");
        // A cloud page has no Hugging Face button and no Finder button.
        let mut c = models_page(mixed());
        assert!(c.thread.menu.lists.open_one(1));
        assert!(!c.thread.menu.lists.page_rows().iter().any(|r| matches!(r, PageRow::Button(Action::OpenPage | Action::Reveal))));
    }

    #[test]
    fn unknown_facts_are_left_out_and_never_guessed() {
        let choice = hub_row(json!({}));
        let entry = choice.entries().into_iter().find(|e| e.id == "own-qwen").unwrap();
        let bare = Entry { about: crate::native::model_strip::model_states::About { repo: "a/b".into(), ..Default::default() }, ..entry };
        let list = facts(&bare, &choice, true);
        assert_eq!(list.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["Made by"], "only the grey line (Local) is known: no date, size, license or description, and no state for a model not added");
        assert_eq!(list[0].1, "Local");
        assert!(list.iter().all(|f| !f.1.trim().is_empty()));
        // A file model shows its file name and folder; Instant shows that it comes with Leko.
        let file = json!({ "id": "own-notes", "name": "Notes", "group": "tool", "kind": "file", "state": "ready", "path": "/data/a/notes.gguf" });
        let choice = ModelChoice::from_value(&json!({ "modelList": [{ "id": "instant", "name": "Instant", "group": "device", "state": "ready" }, file] }));
        let at = |id: &str| facts(&choice.entries().into_iter().find(|e| e.id == id).unwrap(), &choice, false);
        assert_eq!((get(&at("own-notes"), "File"), get(&at("own-notes"), "Folder"), get(&at("own-notes"), "Type")), (Some("notes.gguf"), Some("/data/a"), Some("Local")));
        assert_eq!((get(&at("instant"), "Comes with"), get(&at("instant"), "Company")), (Some("Leko"), None));
        // A size that is not known is not written, a long description stops at three lines ending in dots, and no word claims nothing leaves.
        assert_eq!((size_text(0), size_text(320_000_000), size_text(1_900_000_000)), (String::new(), "320 MB".to_string(), "1.9 GB".to_string()));
        let long = "word ".repeat(200);
        let lines = wrap(&long, line_room(), DESC_LINES);
        assert!(lines.len() == 3 && lines[2].ends_with("...") && lines.iter().all(|l| name_width(l) <= line_room()), "{lines:?}");
        for m in [Model::Instant, Model::Claude, Model::Gemini, Model::Codex] {
            let list = facts(&Entry { id: m.id(), name: m.name().into(), device: !m.is_tool(), state: State::Ready, via: Via::Nothing, about: Default::default() }, &ModelChoice::default(), false);
            assert!(list.iter().all(|f| !f.1.to_lowercase().contains("leaves") && !f.1.to_lowercase().contains("smart")), "{list:?}");
        }
    }
}
