//! One model's own page: its facts (a short description, then a label and a value each), a line and
//! its buttons: for an added model one that shows the file (and copies its Hugging Face link) or
//! just copies the link, then Remove; for one not added yet the Hugging Face page and Add. The same page
//! serves a model that is added (by its id, so a new read of the settings keeps it on the same
//! model) and one found in Browse that is not added yet. The rows, state and keys are in
//! `option_rows`, the facts in `info_lines`, the opening of links in `link_open` and, on macOS,
//! the drawing in `option_layers`.

pub mod info_lines;
pub mod link_open;
pub mod option_rows;
pub mod side_facts;
#[cfg(target_os = "macos")]
pub mod option_layers;

use super::page_rows::{Action, PageRow};
use crate::native::model_strip::model_states::Entry;
use crate::native::model_strip::strip_lists::{ModelChoice, StripLists};
/// A model found in Browse that is not added: what the page shows, the words that add it, and
/// whether it is too big for this Mac.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate { pub entry: Entry, pub words: String, pub block: u8 }

/// The page's model by id (or the candidate), the page to step back to, and the time (ms) until
/// which a click is ignored after "Remove", so a double click cannot reach the list under it.
/// `adding` is true from the first tap on Add, so a second tap starts nothing.
#[derive(Clone, Debug, Default, PartialEq)]
/// `copied_until` is the time (ms) until which the file button says "Link copied"; 0 when it does not.
/// `armed` is the time (ms) of the first tap on "Remove", while it shows "Sure?".
pub struct OneModel { pub id: Option<String>, pub back_scroll: f64, pub quiet_until: f64, pub cand: Option<Candidate>, pub from_browse: bool, pub adding: Option<u64>, pub error: String, pub copied_until: f64, pub armed: Option<f64> }

/// The rows of the model's page: its facts, then a line and the buttons that fit this model.
pub fn rows(lists: &StripLists) -> Vec<PageRow> {
    let Some(e) = lists.one_entry() else { return Vec::new() };
    let cand = lists.one.cand.as_ref();
    // The facts scroll in a room of their own height (up to a most); the buttons sit in a bar below that never moves.
    let facts = lists.fact_list();
    let mut rows = vec![PageRow::Fit(FACTS_H)];
    // Every model shows its facts as cells, side by side.
    let mut i = 0;
    while i < facts.len() {
        let f = &facts[i];
        if i > 0 && !f.0.is_empty() && facts[i - 1].0.is_empty() { rows.push(PageRow::Line); }
        if side_facts::is_cell(&f.0) {
            rows.push(PageRow::Facts(i as u8));
            i += side_facts::run_len(&facts, i);
            continue;
        }
        rows.push(if f.0.is_empty() { PageRow::Text(i as u8) } else { PageRow::Quiet(i as u8) });
        i += 1;
    }
    rows.push(PageRow::Foot);
    let (link, file) = (e.device && link_open::hub_page(&e.about.repo).is_some(), e.device && !e.about.path.is_empty() && std::path::Path::new(&e.about.path).exists());
    // A model not added yet has its Hugging Face page; an added one has one button: the file in Finder (that also copies the link), else the link.
    let one = if cand.is_some() { link.then_some(Action::OpenPage) } else if file { Some(Action::Reveal) } else { link.then_some(Action::CopyLink) };
    let last = match cand { Some(c) if c.block != 0 => Some(Action::Note(c.block)), Some(_) => Some(Action::Add), None if e.id == "instant" => None, None => Some(Action::Remove) };
    rows.extend([one, last].into_iter().flatten().map(PageRow::Button));
    rows
}

/// The most height the facts take before they scroll.
const FACTS_H: u16 = 240;

/// A written list for the probe's scenes: Claude's page over four models.
pub fn scene(lists: &mut StripLists) {
    let e = |id: &str, name: &str, group: &str, st: &str| serde_json::json!({ "id": id, "name": name, "group": group, "state": st });
    let list = serde_json::json!({ "modelList": [e("instant", "Instant", "device", "ready"), e("claude", "Claude", "tool", "ready"), e("gemini", "Gemini", "tool", "connect"), e("codex", "Codex", "tool", "ready")] });
    lists.follow(ModelChoice::from_value(&list));
    lists.show_models_page();
    lists.open_one(1);
}

/// A page of each kind for the probe's pictures: `hub` (added from Hugging Face), `long` (the same
/// with a description of three lines), `file`, `instant`,
/// `candidate` (found in Browse, not added) and `big` (found, but too big for this Mac).
pub fn scene_kind(lists: &mut StripLists, kind: &str) {
    use serde_json::json;
    let instant = json!({ "id": "instant", "name": "Instant", "group": "device", "state": "ready", "bytes": 494_000_000u64 });
    let words = if kind == "long" { "A small chat model that is quick on a laptop and good at short answers. It reads and writes in many languages, follows plain instructions well, and keeps a long talk in mind without slowing down. It is a good first model to try on a Mac with little memory, and it also does simple code and short summaries." } else { "A small chat model that is quick on a laptop and good at short answers." };
    let about = json!({ "maker": "Qwen", "author": "unsloth", "since": "2025-05-05", "license": "apache-2.0", "description": words, "tested": true });
    let hub = json!({ "id": "own-qwen", "name": "Qwen3 4B", "group": "tool", "kind": "hub", "state": "ready", "repo": "Qwen/Qwen3-4B-GGUF", "file": "q.gguf", "bytes": 2_497_280_256u64, "path": "/etc/hosts", "about": about });
    let file = json!({ "id": "own-notes", "name": "Notes", "group": "tool", "kind": "file", "state": "ready", "path": "/etc/hosts" });
    let rows = match kind { "hub" | "long" => vec![instant, hub], "file" => vec![instant, file], _ => vec![instant] };
    lists.follow(ModelChoice::from_value(&json!({ "modelList": rows })));
    lists.show_models_page();
    match kind {
        "hub" | "long" | "file" => { lists.open_one(1); }
        "candidate" | "big" => {
            let about = crate::native::model_strip::model_states::about_of(&json!({ "about": about, "repo": "Qwen/Qwen3-4B-GGUF", "file": "q.gguf", "bytes": 2_497_280_256u64 }));
            let entry = Entry { id: "Qwen/Qwen3-4B-GGUF".into(), name: "Qwen3 4B".into(), device: true, state: crate::native::model_strip::model_states::State::Missing, via: crate::native::model_strip::model_states::Via::Nothing, about };
            lists.open_candidate(Candidate { entry, words: "{}".into(), block: if kind == "big" { 3 } else { 0 } });
        }
        _ => { lists.open_one(0); }
    }
}

#[cfg(test)]
pub(crate) mod fixtures {
    use crate::native::controller::Controller;
    use crate::native::model_strip::strip_lists::{ModelChoice, Open, Page, StripLists};
    use crate::native::settings_pages::add_model::form::form_fields::Way;
    use serde_json::{json, Value};

    pub fn entry(id: &str, name: &str, group: &str, state: &str) -> Value { json!({ "id": id, "name": name, "group": group, "state": state }) }

    /// Instant and Codex ready, Claude ready, Gemini not set up.
    pub fn mixed() -> ModelChoice {
        ModelChoice::from_value(&json!({ "modelList": [entry("instant", "Instant", "device", "ready"), entry("claude", "Claude", "tool", "ready"), entry("gemini", "Gemini", "tool", "connect"), entry("codex", "Codex", "tool", "ready")] }))
    }

    /// The strip of `mixed()` with the Add model page open on the form `way`.
    pub fn add_form_lists(way: Way) -> StripLists {
        let mut lists = StripLists::default();
        lists.follow(mixed());
        lists.toggle(Open::Menu);
        lists.show_models_page();
        lists.show_add_page();
        lists.open_form(way);
        lists
    }

    /// A model added from Hugging Face (made-up names), its file said to be at `path`.
    pub fn hub_row(repo: &str, path: &str) -> Value {
        json!({ "id": "own-qwen", "name": "Qwen3 4B", "group": "tool", "kind": "hub", "state": "ready", "repo": repo, "file": "q.gguf", "bytes": 2_497_280_256u64, "path": path, "about": { "maker": "Qwen", "since": "2025-04-28" } })
    }

    /// A model added from a file on this Mac (made-up names).
    pub fn file_row(path: &str) -> Value { json!({ "id": "own-notes", "name": "Notes", "group": "tool", "kind": "file", "state": "ready", "path": path }) }

    /// The page of `row` (after Instant) open on the Models page's second row.
    pub fn one_page(row: Value) -> Controller {
        let mut c = models_page(ModelChoice::from_value(&json!({ "modelList": [entry("instant", "Instant", "device", "ready"), row] })));
        assert!(c.thread.menu.lists.open_one(1));
        c
    }

    /// The buttons of the open page, in order.
    pub fn buttons(c: &Controller) -> Vec<crate::native::settings_pages::page_rows::Action> {
        use crate::native::settings_pages::page_rows::PageRow;
        c.thread.menu.lists.page_rows().into_iter().filter_map(|r| if let PageRow::Button(a) = r { Some(a) } else { None }).collect()
    }

    /// The Models page open over `choice`, the voice's posts drained.
    pub fn models_page(choice: ModelChoice) -> Controller {
        let mut c = Controller::new(false);
        c.click_down(0.0);
        c.thread.menu.lists.follow(choice);
        c.menu_toggle();
        c.menu_row(2, 1.0);
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Menu, Page::Models));
        c.take_posts();
        c
    }
}
