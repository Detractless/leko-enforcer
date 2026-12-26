//! The facts on a model's page, as plain words with no drawing: a short description (at most three
//! lines) and then one label and value for each fact that is known. A fact that is not known is
//! left out, never guessed. A Hugging Face model, a file on this Mac, Instant and a cloud model
//! each show what is true of them, so every kind and state is checked in a fast test.

use super::super::model_rows::fit_name;
use crate::native::model_strip::model_states::{Entry, ModelChoice, State, Via};
use crate::native::model_strip::strip_lists::StripLists;
use super::side_facts::BY_LINE;
use crate::corner_column::page_width::WIDE_W;
use crate::native::model_strip::strip_sizes::{name_width, BAR_W, BUTTON_PAD, HINT_PT, NAME_PT, ROWS_X};

/// How wide a line of a wide page (Browse or one model) may be: the 420 wide rows less the padding on both sides.
pub fn line_room() -> f64 { WIDE_W - 2.0 * ROWS_X - 2.0 * BUTTON_PAD }

/// Where the kind in the title row ends: in line with the right end of the facts under it.
pub fn kind_end() -> f64 { WIDE_W - ROWS_X - BUTTON_PAD }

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
    // A Hugging Face model: an added one shows its State and Size; one found in Browse also its
    // maker (one grey line before the description), upload date, license and "Tested with Leko".
    let hub = entry.device && !a.repo.is_empty();
    if hub && candidate && !a.maker.trim().is_empty() { out.insert(0, (BY_LINE.to_string(), a.maker.clone())); }
    let mut put = |label: &str, value: String| if !value.trim().is_empty() { out.push((label.to_string(), value)); };
    if hub {
        if !candidate { put("State", state_text(entry, choice).to_string()); }
        put("Size", size_text(a.bytes));
        if candidate {
            put("Upload date", date_text(&a.since));
            put("License", license_text(&a.license));
            if a.tested { put("Leko", "Tested with Leko".to_string()); }
        }
        return out;
    } else if entry.device && !a.path.is_empty() {
        let path = std::path::Path::new(&a.path);
        if !candidate { put("State", state_text(entry, choice).to_string()); }
        put("File", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
        put("Folder", path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default());
        return out;
    } else if entry.device {
        // Instant: its state, and its size on disk when its files are here and the size is known.
        if !candidate { put("State", state_text(entry, choice).to_string()); }
        if entry.state == State::Ready { put("Size", size_text(a.bytes)); }
        return out;
    } else if !entry.device {
        // A cloud model: the description, then State and where messages go side by side (its kind is in the title row's corner).
        drop(put);
        if !candidate { out.push(("State".to_string(), state_text(entry, choice).to_string())); }
        let company = company_of(entry);
        if !company.trim().is_empty() { out.push(("Messages go to".to_string(), company)); }
        return out;
    }
    if !candidate { put("State", state_text(entry, choice).to_string()); }
    out
}

/// The kind of `e`, drawn small and grey at the right end of the title row: "Cloud via API"
/// for a model reached by a key, "Local on disk" for any model on this Mac, else "Cloud via CLI".
/// The words are the ones of the model list's hints.
pub fn kind_of(e: &Entry) -> &'static str {
    use crate::native::model_strip::local_pick::bar_rows::{HINT_CLOUD, HINT_CLOUD_KEY, HINT_LOCAL};
    match (e.device, e.via) { (_, Via::Key) => HINT_CLOUD_KEY, (true, _) => HINT_LOCAL, _ => HINT_CLOUD }
}

/// How wide `kind` is drawn: at the hint size, scaled from the measure taken at the name size.
pub fn kind_width(kind: &str) -> f64 { name_width(kind) * HINT_PT / NAME_PT }

impl StripLists {
    /// The kind of the page's model; empty when the model is gone.
    pub fn kind(&self) -> &'static str { self.one_entry().as_ref().map_or("", kind_of) }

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
        assert!(list[0].0.is_empty() && list[0].1.starts_with("A small chat model"), "an added model starts with its description, with no label and no grey line");
        for (label, value) in [("State", "Ready"), ("Size", "2.5 GB")] {
            assert_eq!(get(&list, label), Some(value), "{label}");
        }
        for gone in ["Name", "File", "File by", "On Hugging Face since", "Type", "Upload date", "License", "Leko", "Made by"] { assert_eq!(get(&list, gone), None, "{gone} is not a fact"); }
        assert!(list.iter().all(|f| f.1 != "q.gguf"), "no file name is shown");
        let tested = hub_row(json!({ "maker": "Qwen", "since": "2025-04-28", "license": "mit", "tested": true }));
        let t = facts(&tested.entries().into_iter().find(|e| e.id == "own-qwen").unwrap(), &tested, true);
        assert_eq!(t.iter().filter(|f| super::super::side_facts::is_cell(&f.0)).map(|f| f.0.as_str()).collect::<Vec<_>>(), ["Size", "Upload date", "License", "Leko"], "a candidate has no state; the tested one is the fourth fact");
        assert_eq!(get(&t, "Leko"), Some("Tested with Leko"));
        assert_eq!((date_text("2025-05-05"), license_text("other"), license_text("mit"), date_text("soon")), ("May 5, 2025".to_string(), String::new(), "MIT".to_string(), "soon".to_string()));
        // Through the page: one button, then Remove. A file that is not there offers the link only.
        let _one = super::super::link_open::one_tap_at_a_time();
        let mut c = models_page(choice);
        assert!(c.thread.menu.lists.open_one(1));
        let rows = c.thread.menu.lists.page_rows();
        assert!(!rows.contains(&PageRow::Button(Action::Reveal)) && rows.contains(&PageRow::Button(Action::CopyLink)), "the file is not at that place, so there is nothing to show");
        let file = std::env::temp_dir().join(format!("leko-qwen-{}.gguf", std::process::id()));
        std::fs::write(&file, b"x").unwrap();
        let path = file.to_string_lossy().to_string();
        let mut c = models_page(hub_row_at(&path));
        assert!(c.thread.menu.lists.open_one(1));
        let rows = c.thread.menu.lists.page_rows();
        let items: Vec<_> = rows.iter().filter_map(|r| if let PageRow::Button(a) = r { Some(*a) } else { None }).collect();
        assert_eq!(items, [Action::Reveal, Action::Remove]);
        let w = crate::native::settings_pages::page_sizes::pills_w(&rows);
        assert!(w <= crate::native::model_strip::strip_sizes::BAR_W, "two pills fit the bar: {w}");
        let _ = (super::super::link_open::take_opened(), super::super::link_open::take_copied());
        c.menu_row(0, 10.0);
        let opened = super::super::link_open::take_opened();
        assert_eq!(opened, [vec!["-R".to_string(), path]], "the one tap shows the file and opens no page");
        assert_eq!(super::super::link_open::take_copied(), ["https://huggingface.co/Qwen/Qwen3-4B-GGUF"]);
        let _ = std::fs::remove_file(&file);
        assert!(c.take_posts().is_empty(), "opening a link sends no word");
    }

    #[test]
    fn a_downloaded_and_a_cloud_model_each_show_their_own_facts() {
        // A downloaded model shows State and Size only.
        let down = hub_row_at("/m/own-qwen/q.gguf");
        let list = facts(&down.entries().into_iter().find(|e| e.id == "own-qwen").unwrap(), &down, false);
        assert_eq!([get(&list, "State"), get(&list, "Size"), get(&list, "Upload date")], [Some("Ready"), Some("2.5 GB"), None]);
        let choice = mixed();
        let of = |id: &str| facts(&choice.entries().into_iter().find(|e| e.id == id).unwrap(), &choice, false);
        let claude = of("claude");
        assert_eq!(get(&claude, "Made by"), None, "the kind has no line under the title: it is in the corner");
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
        assert_eq!((kind_of(&key.entries()[0]), get(&list, "Messages go to"), get(&list, "Made by")), ("Cloud via API", Some("OpenAI"), None));
        assert_eq!((kind_of(&choice.entries()[1]), kind_of(&choice.entries()[0])), ("Cloud via CLI", "Local on disk"), "a tool is by CLI and Instant is local");
        assert!(list.iter().all(|f| !f.1.contains("sk-") && !f.1.to_lowercase().contains("nothing leaves")), "{list:?}");
        // A cloud page has no Hugging Face button and no Finder button.
        let mut c = models_page(mixed());
        assert!(c.thread.menu.lists.open_one(1));
        assert!(!c.thread.menu.lists.page_rows().iter().any(|r| matches!(r, PageRow::Button(Action::OpenPage | Action::Reveal | Action::CopyLink))));
    }

    #[test]
    fn unknown_facts_are_left_out_and_never_guessed() {
        let choice = hub_row(json!({}));
        let entry = choice.entries().into_iter().find(|e| e.id == "own-qwen").unwrap();
        let bare = Entry { about: crate::native::model_strip::model_states::About { repo: "a/b".into(), ..Default::default() }, ..entry };
        let list = facts(&bare, &choice, true);
        assert!(list.is_empty(), "nothing is known: no maker, date, size, license or description, and no state for a model not added: {list:?}");
        assert_eq!(kind_of(&bare), "Local on disk");
        // A file model shows its file name and folder; Instant shows its state.
        let file = json!({ "id": "own-notes", "name": "Notes", "group": "tool", "kind": "file", "state": "ready", "path": "/data/a/notes.gguf" });
        let choice = ModelChoice::from_value(&json!({ "modelList": [{ "id": "instant", "name": "Instant", "group": "device", "state": "ready" }, file] }));
        let at = |id: &str| facts(&choice.entries().into_iter().find(|e| e.id == id).unwrap(), &choice, false);
        assert_eq!((get(&at("own-notes"), "File"), get(&at("own-notes"), "Folder"), get(&at("own-notes"), "Type")), (Some("notes.gguf"), Some("/data/a"), None), "no Type row: the kind is in the corner");
        assert_eq!(choice.entries().iter().map(kind_of).collect::<Vec<_>>(), ["Local on disk", "Local on disk"], "Instant and a file say Local on disk");
        assert_eq!((get(&at("instant"), "Comes with"), get(&at("instant"), "Size"), get(&at("instant"), "State")), (None, None, Some("Ready")), "Instant says no Comes with; with no size it has no Size");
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

    /// The corner of the page and the small model list say the kind in the same three words.
    #[test]
    fn the_kind_reads_local_on_disk_cloud_via_cli_or_cloud_via_api() {
        let item = |id: &str, group: &str, kind: &str| json!({ "id": id, "name": id, "group": group, "kind": kind, "state": "ready" });
        let list = vec![item("instant", "device", "builtin"), item("own-file", "tool", "file"), item("claude", "tool", "builtin"), item("own-keyed", "tool", "key"), item("own-cli", "tool", "tool")];
        let choice = ModelChoice::from_value(&json!({ "chosenModel": "instant", "modelList": list }));
        let corner: Vec<_> = choice.entries().iter().map(|e| (e.id.clone(), kind_of(e))).collect();
        assert_eq!(corner, [("instant".to_string(), "Local on disk"), ("own-file".to_string(), "Local on disk"), ("claude".to_string(), "Cloud via CLI"), ("own-keyed".to_string(), "Cloud via API"), ("own-cli".to_string(), "Cloud via CLI")]);
        let mut lists = StripLists::default();
        lists.follow(choice);
        let hints: Vec<_> = lists.model_rows().iter().map(|r| r.hint.clone()).collect();
        assert_eq!(hints, ["Local on disk", "Cloud via CLI", "Cloud via API", "Cloud via CLI"], "the small list after the shown model's name");
        assert!(corner.iter().all(|c| c.1 != "Local" && !c.1.ends_with("API key")), "the old words are gone");
    }

    fn full_about() -> serde_json::Value {
        json!({ "maker": "Qwen", "author": "unsloth", "since": "2025-04-28", "license": "mit", "tested": true, "description": "A small chat model." })
    }

    #[test]
    fn an_added_local_model_shows_only_its_state_and_its_size() {
        let choice = hub_row(full_about());
        let entry = choice.entries().into_iter().find(|e| e.id == "own-qwen").unwrap();
        let list = facts(&entry, &choice, false);
        assert_eq!(list.iter().filter(|f| !f.0.is_empty()).map(|f| f.0.as_str()).collect::<Vec<_>>(), ["State", "Size"], "State then Size and no other fact: {list:?}");
        assert!(list.iter().all(|f| !["Qwen", "unsloth", "April 28, 2025", "MIT", "Tested with Leko"].iter().any(|w| f.1.contains(w))), "no creator, date, license or tested line: {list:?}");
        // No known size: the Size fact is left out.
        let none = Entry { about: crate::native::model_strip::model_states::About { bytes: 0, ..entry.about.clone() }, ..entry };
        assert_eq!(facts(&none, &choice, false).iter().filter(|f| !f.0.is_empty()).map(|f| f.0.as_str()).collect::<Vec<_>>(), ["State"]);
        // The page itself carries the same two facts and one row of cells.
        let c = super::super::fixtures::one_page(super::super::fixtures::hub_row("Qwen/Qwen3-4B-GGUF", "/m/q.gguf"));
        let page = c.thread.menu.lists.fact_list();
        assert_eq!(page.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["State", "Size"], "{page:?}");
        assert_eq!(c.thread.menu.lists.page_rows().iter().filter(|r| matches!(r, PageRow::Facts(_))).count(), 1);
    }

    #[test]
    fn a_model_not_added_yet_keeps_its_creator_date_and_license() {
        let choice = hub_row(full_about());
        let entry = choice.entries().into_iter().find(|e| e.id == "own-qwen").unwrap();
        let list = facts(&entry, &choice, true);
        assert_eq!(list[0], ("Made by".to_string(), "Qwen".to_string()), "the grey line holds only the maker");
        assert_eq!([get(&list, "Upload date"), get(&list, "License"), get(&list, "Size"), get(&list, "Leko")], [Some("April 28, 2025"), Some("MIT"), Some("2.5 GB"), Some("Tested with Leko")]);
        assert_eq!(get(&list, "State"), None, "it has no state yet");
        assert_eq!(kind_of(&entry), "Local on disk", "it says Local on disk in the corner");
        let nameless = Entry { about: crate::native::model_strip::model_states::About { maker: String::new(), ..entry.about.clone() }, ..entry };
        assert_eq!(get(&facts(&nameless, &choice, true), "Made by"), None, "no line when the maker is not known");
    }
}
