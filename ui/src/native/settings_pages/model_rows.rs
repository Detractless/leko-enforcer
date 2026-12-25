//! The Models page's row list and what a tap on a row does. Plain state with no drawing: the
//! on-device models, a line, then the tools in the bar's order, each with its one mark. A model row
//! is `Action::Entry(i)`, `i` being its place in the written list. With no models, or a settings
//! file that cannot be read, the page holds one dimmed note row and no switch.

use super::page_rows::{Action, PageRow};
use crate::native::model_strip::model_states::{Entry, Model, ModelChoice, State, Via};
use crate::native::model_strip::strip_lists::Icon;
use crate::native::model_strip::strip_sizes::{name_width, BUTTON_PAD, BAR_W, ICON_GAP, ICON_W, ROWS_X, SWITCH_W};

/// The one mark at a row's right end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark { Switch(bool), Download, Connect, Ring(u8) }

/// The page's rows: the on-device models, a line, then the tools, then a line and "Add model". A
/// line is drawn only between the two kinds.
pub fn rows(choice: &ModelChoice) -> Vec<PageRow> {
    if choice.unreadable { return vec![PageRow::Item(Action::Note(1))]; }
    let entries = choice.entries();
    if entries.is_empty() { return vec![PageRow::Item(Action::Note(0))]; }
    let pick = |device: bool| entries.iter().enumerate().filter(move |(_, e)| e.device == device).map(|(i, _)| PageRow::Item(Action::Entry(i))).collect::<Vec<_>>();
    let (device, tools) = (pick(true), pick(false));
    let line = if device.is_empty() || tools.is_empty() { vec![] } else { vec![PageRow::Line] };
    [device, line, tools, vec![PageRow::Line, PageRow::Item(Action::AddModel)]].concat()
}

/// The entry behind `action`, if it is a model row (a row of the Add model page counts, as a model with no files).
pub fn entry_of(choice: &ModelChoice, action: Action) -> Option<Entry> {
    match action {
        Action::Entry(i) => choice.entries().get(i).cloned(),
        Action::AddEntry(i) => choice.add_models.get(i).map(|a| Entry { id: a.id.clone(), name: a.name.clone(), device: true, state: State::Missing, via: Via::Nothing, about: Default::default() }),
        _ => None,
    }
}

/// The mark for `entry`: a switch when it is ready (on while it is shown), the download icon when
/// its files are not on this Mac, the connect icon when its tool is not found or signed out.
pub fn mark_of(choice: &ModelChoice, entry: &Entry) -> Mark {
    match entry.state {
        State::Ready => Mark::Switch(!choice.hidden.contains(&entry.id)),
        State::Missing => choice.fetch.percent(&entry.id).map_or(Mark::Download, Mark::Ring),
        State::Loading => Mark::Ring(choice.fetch.percent(&entry.id).unwrap_or(0)),
        State::Connect => Mark::Connect,
    }
}

/// The 15 pt icon of a model row: the known models have their own, an unknown on-device model the bolt.
pub fn icon_of(entry: &Entry) -> Option<Icon> {
    Model::parse(&entry.name).filter(|m| m.id() == entry.id).map(Model::icon).or(entry.device.then_some(Icon::Bolt)).or((entry.via != Via::Nothing).then_some(Icon::Cube))
}

/// A tap on model row `i`. A switch flips at once and its word comes back (the last shown ready
/// model cannot be turned off, so a tap on it sends nothing); a connect mark asks to connect;
/// a download mark starts the download (`get_model_`) and a ring stops it (`stop_model_`).
pub fn tap(choice: &mut ModelChoice, i: usize) -> Option<String> {
    if choice.unreadable { return None; }
    let entry = choice.entries().get(i)?.clone();
    match mark_of(choice, &entry) {
        Mark::Download => { choice.start_fetch(&entry.id, &entry.name); Some(format!("get_model_{}", entry.id)) }
        Mark::Ring(_) => { choice.stop_fetch(&entry.id); Some(format!("stop_model_{}", entry.id)) }
        Mark::Connect => Some(format!("connect_model_{}", entry.id)),
        Mark::Switch(_) => {
            if let Some(at) = choice.hidden.iter().position(|h| *h == entry.id) {
                choice.hidden.remove(at);
                return Some(format!("show_model_{}", entry.id));
            }
            if choice.entries().iter().filter(|e| choice.is_id_offered(&e.id)).count() <= 1 { return None; }
            choice.hidden.push(entry.id.clone());
            Some(format!("hide_model_{}", entry.id))
        }
    }
}

/// Where a model row's name starts, and the most room it has before the mark.
pub fn label_x(entry: &Entry) -> f64 { if icon_of(entry).is_some() { BUTTON_PAD + ICON_W + ICON_GAP } else { BUTTON_PAD } }

pub fn label_room(entry: &Entry) -> f64 { BAR_W - 2.0 * ROWS_X - BUTTON_PAD - SWITCH_W - ICON_GAP - label_x(entry) }

/// The room a name has when a hint sits between it and the mark.
pub fn hint_room(entry: &Entry, hint: &str) -> f64 { label_room(entry) - name_width(hint) - ICON_GAP }

/// `name` as it is drawn: in full when it fits `room`, else cut with three dots on the end.
pub fn fit_name(name: &str, room: f64) -> String {
    if name_width(name) <= room { return name.to_string(); }
    let chars: Vec<char> = name.chars().collect();
    (0..chars.len()).rev().map(|n| format!("{}...", chars[..n].iter().collect::<String>().trim_end()))
        .find(|text| name_width(text) <= room).unwrap_or_else(|| "...".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::controller::Controller;
    use crate::native::model_strip::strip_lists::{Open, Page};
    use serde_json::{json, Value};

    fn entry(id: &str, name: &str, group: &str, state: &str) -> Value { json!({"id": id, "name": name, "group": group, "state": state}) }

    fn mixed() -> ModelChoice {
        ModelChoice::from_value(&json!({"modelList": [
            entry("instant", "Instant", "device", "missing"),
            entry("claude", "Claude", "tool", "ready"),
            entry("gemini", "Gemini", "tool", "connect"),
            entry("codex", "Codex", "tool", "ready"),
        ]}))
    }

    fn page(choice: ModelChoice) -> Controller {
        let mut c = Controller::new(false);
        c.click_down(0.0);
        c.thread.menu.lists.follow(choice);
        c.menu_toggle();
        c.menu_row(2, 1.0);
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Menu, Page::Models));
        c.take_posts();
        c
    }

    #[test]
    fn the_models_page_lists_on_device_models_a_line_and_the_tools_in_the_bar_order() {
        use PageRow::{Item, Line};
        assert_eq!(rows(&mixed()), [Item(Action::Entry(0)), Line, Item(Action::Entry(1)), Item(Action::Entry(2)), Item(Action::Entry(3)), Line, Item(Action::AddModel)]);
        let names: Vec<String> = rows(&mixed()).iter().filter_map(|r| if let Item(a) = r { entry_of(&mixed(), *a) } else { None }).map(|e| e.name).collect();
        assert_eq!(names, ["Instant", "Claude", "Gemini", "Codex"]);
        // The height is the one row-list rule: 32 + 4 + 5 rows of 32 + 2 lines of 9 + 10.
        let c = page(mixed());
        assert_eq!(c.thread.menu.lists.page_extra() + 76.0, 32.0 + 4.0 + 5.0 * 32.0 + 2.0 * 9.0 + 10.0);
        // The title is a back arrow and the bold word, and nothing sits at the top right.
        #[cfg(target_os = "macos")]
        assert_eq!(super::super::state_icons::Glyph::Back.size(), (6.0, 10.0));
        assert_eq!(c.thread.menu.lists.page_items(), 5, "four models and Add model");
        // An older file has no list: rows come from the tools until the first list arrives.
        let old = ModelChoice::from_value(&json!({"chosenModel": "claude", "modelTools": ["claude"]}));
        let marks: Vec<Mark> = old.entries().iter().map(|e| mark_of(&old, e)).collect();
        assert_eq!(marks, [Mark::Switch(true), Mark::Switch(true), Mark::Connect, Mark::Connect]);
        assert_eq!(rows(&old).len(), 7, "four rows, the line, a line and Add model");
    }

    #[test]
    fn each_model_row_shows_one_mark_for_its_state_and_no_state_word() {
        let mut choice = mixed();
        choice.hidden = vec!["codex".to_string()];
        let marks: Vec<Mark> = choice.entries().iter().map(|e| mark_of(&choice, e)).collect();
        assert_eq!(marks, [Mark::Download, Mark::Switch(true), Mark::Connect, Mark::Switch(false)]);
        for a in 0..4 {
            let label = Action::Entry(a).label();
            assert!(label.is_empty(), "a model row has no hint or state word of its own");
        }
        for word in ["ready", "missing", "connect", "Connected", "Not set up"] {
            assert!(choice.entries().iter().all(|e| e.name != word));
        }
        assert_eq!(icon_of(&choice.entries()[1]), Some(Icon::Claude));
        assert_eq!(icon_of(&choice.entries()[0]), Some(Icon::Bolt));
    }

    #[test]
    fn a_long_name_ends_in_dots_and_never_runs_under_the_mark() {
        let long = "ABCDEFGHIJKLMNOPQRSTUVWX";
        assert_eq!(long.chars().count(), 24);
        let e = Entry { id: "long".into(), name: long.into(), device: false, state: State::Ready, via: Via::Nothing, about: Default::default() };
        let (room, x) = (label_room(&e), label_x(&e));
        assert!(x + room + ICON_GAP <= BAR_W - 2.0 * ROWS_X - BUTTON_PAD - SWITCH_W + 0.01, "the name's room ends before the mark");
        let shown = fit_name(long, room);
        assert!(shown == long || shown.ends_with("..."), "{shown}");
        assert!(name_width(&shown) <= room, "{shown} is {} wide in {room}", name_width(&shown));
        assert_eq!(fit_name("Claude", room), "Claude");
        assert_eq!(fit_name(long, 0.0), "...");
        assert_eq!(fit_name(long, 60.0).chars().filter(|c| *c == '.').count(), 3);
        assert!(name_width(&fit_name(long, 60.0)) <= 60.0);
    }

    #[test]
    fn an_empty_list_and_an_unreadable_file_each_show_one_plain_row() {
        let empty = ModelChoice::from_value(&json!({"modelList": []}));
        assert_eq!(rows(&empty), [PageRow::Item(Action::Note(0))]);
        assert_eq!(Action::Note(0).label(), "No models");
        let mut bad = mixed();
        bad.unreadable = true;
        assert_eq!(rows(&bad), [PageRow::Item(Action::Note(1))], "one row and no switch");
        assert_eq!(Action::Note(1).label(), "Can't read settings");
        assert_eq!(tap(&mut bad, 1), None);
        let c = page(bad);
        assert_eq!(c.thread.menu.lists.page_items(), 1);
        let c = page(empty);
        assert_eq!(c.thread.menu.lists.page_items(), 1);
    }

    fn mark_at(c: &Controller, i: usize) -> Mark {
        let choice = c.thread.menu.lists.choice();
        mark_of(choice, &choice.entries()[i])
    }

    // Cited by the model-choice contract under this name; a download mark starts a download now.
    #[test]
    fn a_tap_on_a_download_mark_does_nothing_in_this_piece() {
        let mut c = page(mixed());
        c.menu_row(0, 10.0);
        assert_eq!(c.take_posts(), ["get_model_instant"], "the download is asked for, once");
        // A switch flips and sends one word; connect sends its word.
        c.menu_row(1, 11.0);
        assert_eq!(c.take_posts(), ["hide_model_claude"]);
        c.menu_row(1, 12.0);
        assert_eq!(c.take_posts(), ["show_model_claude"]);
        c.menu_row(2, 13.0);
        assert_eq!(c.take_posts(), ["connect_model_gemini"]);
    }

    #[test]
    fn a_tap_on_the_download_mark_starts_one_download_and_shows_the_ring_and_percent() {
        let mut c = page(mixed());
        assert_eq!(mark_at(&c, 0), Mark::Download);
        c.menu_row(0, 10.0);
        assert_eq!(c.take_posts(), ["get_model_instant"], "exactly one word");
        assert_eq!(mark_at(&c, 0), Mark::Ring(0), "the ring starts at 0");
        c.handle_message(&json!({"type": "model_progress", "id": "instant", "percent": 42}), 11.0);
        assert_eq!(mark_at(&c, 0), Mark::Ring(42), "the percent follows the events");
        // A read of the settings file keeps the ring at the latest percent.
        let mut read = mixed();
        read.list.as_mut().unwrap()[0].state = State::Loading;
        c.thread.menu.lists.follow(read);
        assert_eq!(mark_at(&c, 0), Mark::Ring(42));
        // Return on the lit row asks the same, once.
        let mut c = page(mixed());
        c.thread.menu.hot = crate::native::thread::corner_menu::Hot::Row(0);
        assert_eq!(c.page_key(36, 20.0), Some(true));
        assert_eq!(c.take_posts(), ["get_model_instant"]);
    }

    #[test]
    fn a_tap_on_the_ring_stops_the_download() {
        let mut c = page(mixed());
        c.menu_row(0, 10.0);
        c.handle_message(&json!({"type": "model_progress", "id": "instant", "percent": 30}), 11.0);
        c.take_posts();
        c.menu_row(0, 12.0);
        assert_eq!(c.take_posts(), ["stop_model_instant"], "exactly one word");
        assert_eq!(mark_at(&c, 0), Mark::Download, "the row is back to its download mark");
        c.handle_message(&json!({"type": "model_progress", "id": "instant", "status": "stopped"}), 13.0);
        assert_eq!((mark_at(&c, 0), c.thread.menu.lists.choice().fetch.hint("instant")), (Mark::Download, None), "a stop shows no hint");
    }

    #[test]
    fn a_failed_download_shows_one_short_hint_and_the_download_mark() {
        let hints = [("no_space", "No space"), ("offline", "Offline"), ("failed", "Failed"), ("unavailable", "Unavailable")];
        for (status, hint) in hints {
            let mut c = page(mixed());
            c.menu_row(0, 10.0);
            c.take_posts();
            c.handle_message(&json!({"type": "model_progress", "id": "instant", "status": status}), 11.0);
            assert_eq!(mark_at(&c, 0), Mark::Download, "{status}: the download mark is back");
            assert_eq!(c.thread.menu.lists.choice().fetch.hint("instant"), Some(hint));
            // It stays over a read of the settings file, and goes with the next tap.
            c.thread.menu.lists.follow(mixed());
            assert_eq!(c.thread.menu.lists.choice().fetch.hint("instant"), Some(hint), "{status}: it stays");
            c.menu_row(0, 12.0);
            assert_eq!(c.thread.menu.lists.choice().fetch.hint("instant"), None, "{status}: the next tap clears it");
            // Or it goes when the page shuts.
            c.handle_message(&json!({"type": "model_progress", "id": "instant", "status": status}), 13.0);
            c.thread.menu.lists.fold();
            assert_eq!(c.thread.menu.lists.choice().fetch.hint("instant"), None, "{status}: the page shut");
        }
        // With a hint and a 24 character name the name ends in dots and nothing overlaps.
        let e = Entry { id: "long".into(), name: "ABCDEFGHIJKLMNOPQRSTUVWX".into(), device: true, state: State::Missing, via: Via::Nothing, about: Default::default() };
        for (_, hint) in hints {
            let room = hint_room(&e, hint);
            let shown = fit_name(&e.name, room);
            assert!(shown.ends_with("..."), "{shown}");
            assert!(label_x(&e) + name_width(&shown) + ICON_GAP + name_width(hint) <= label_x(&e) + label_room(&e), "{hint} fits beside {shown}");
        }
    }

    #[test]
    fn a_download_goes_on_after_the_page_shuts_and_the_ring_is_back_on_reopen() {
        let mut c = page(mixed());
        c.menu_row(0, 10.0);
        c.handle_message(&json!({"type": "model_progress", "id": "instant", "percent": 55}), 11.0);
        c.take_posts();
        c.close_menu();
        assert!(!c.thread.menu.lists.is_open());
        assert!(c.take_posts().iter().all(|p| !p.starts_with("stop_model_")), "shutting the page stops nothing");
        c.handle_message(&json!({"type": "model_progress", "id": "instant", "percent": 90}), 12.0);
        c.thread.menu.lists.follow(mixed());
        c.menu_toggle();
        c.menu_row(2, 13.0);
        assert_eq!(c.thread.menu.lists.page, Page::Models);
        assert_eq!(mark_at(&c, 0), Mark::Ring(90), "the ring shows the latest percent");
    }
}
