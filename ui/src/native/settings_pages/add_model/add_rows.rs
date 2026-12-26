//! The "Add model" page's row list and what a tap on a row does. Plain state with no drawing: one
//! row for each listed model that has no row on the Models page yet (`addModels`), each with its
//! name, its size and a download mark. With nothing to add the page holds one dimmed note row.

use crate::native::model_strip::model_states::ModelChoice;
use crate::native::model_strip::strip_lists::{Page, StripLists};
use crate::native::settings_pages::add_model::form::{form_fields::Way, form_state::Form};
use crate::native::settings_pages::page_rows::{Action, PageRow};

/// The page's rows, top to bottom: the two ways to add a cloud model (always there), a line, then
/// one row for each model that can be downloaded, or the one dimmed note when there is none.
pub fn rows(choice: &ModelChoice) -> Vec<PageRow> {
    let (hub, file) = if choice.runner_missing { (Action::Needs(0), Action::Needs(1)) } else { (Action::AddHub, Action::AddFile) };
    let ways = [PageRow::Item(Action::AddKey), PageRow::Item(Action::AddTool), PageRow::Item(hub), PageRow::Item(file)];
    // With no built-in model left to download the page simply ends after the four ways: no line, no note.
    if choice.add_models.is_empty() { return ways.to_vec(); }
    let listed = (0..choice.add_models.len()).map(|i| PageRow::Item(Action::AddEntry(i)));
    ways.into_iter().chain([PageRow::Line]).chain(listed).collect()
}

/// A tap on row `i`: the download starts (the model gets its row with the ring) and the word to
/// send comes back. A tap on the note row does nothing. A removed built-in model has no size and
/// nothing to download, so it gets no ring: its word alone asks the voice to bring it back.
pub fn tap(choice: &mut ModelChoice, i: usize) -> Option<String> {
    let add = choice.add_models.get(i)?.clone();
    if !add.size.is_empty() { choice.start_fetch(&add.id, &add.name); }
    Some(format!("get_model_{}", add.id))
}

impl StripLists {
    /// The "Add model" row of the Models page opens this page from its first row.
    pub fn show_add_page(&mut self) { (self.page, self.scroll) = (Page::Add, 0.0); }

    /// A tap on "API key" or "Command-line tool": that form opens, empty, on top of the Add page.
    pub fn open_form(&mut self, way: Way) {
        (self.form, self.page, self.scroll) = (Some(Form::new(way)), Page::Form, 0.0);
    }

    /// The rows of the open form, one tappable row for each field and the state row last.
    pub fn form_rows(&self) -> Vec<PageRow> {
        let count = self.form.as_ref().map_or(0, |f| f.rows().len());
        (0..count).map(|i| PageRow::Item(Action::FormRow(i))).collect()
    }

    /// The text of each row of the open form.
    pub fn form_lines(&self) -> Vec<String> { self.form.as_ref().map(Form::lines).unwrap_or_default() }

    /// Whether every row of the open form is filled, so its Add pill is solid.
    pub fn form_hints(&self) -> Vec<super::form::form_lines::RowHint> { self.form.as_ref().map(Form::hints).unwrap_or_default() }
    pub fn form_ready(&self) -> bool { self.form.as_ref().is_some_and(Form::ready) }

    /// A tap on row `i` of the Add model page: the download starts, the page steps back to Models
    /// and the word to send comes back.
    pub fn tap_add(&mut self, i: usize) -> Option<String> {
        let word = tap(&mut self.config, i)?;
        (self.page, self.scroll) = (Page::Models, 0.0);
        Some(word)
    }

    /// A `model_progress` event for the ring or the hint of a row; true when it was one.
    pub fn progress(&mut self, event: &serde_json::Value) -> bool { self.config.apply_progress(event) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::controller::Controller;
    use crate::native::model_strip::strip_lists::Open;
    use crate::native::settings_pages::model_rows::{mark_of, Mark};
    use crate::native::thread::corner_menu::Hot;
    use serde_json::json;

    fn entry(id: &str, group: &str, state: &str) -> serde_json::Value { json!({"id": id, "name": id, "group": group, "state": state}) }

    fn choice(add: serde_json::Value) -> ModelChoice {
        ModelChoice::from_value(&json!({"modelList": [entry("instant", "device", "ready"), entry("claude", "tool", "ready")], "addModels": add}))
    }

    /// The bar with the Models page open, then a tap on its last row, "Add model".
    fn add_page(add: serde_json::Value) -> Controller {
        let mut c = Controller::new(false);
        c.click_down(0.0);
        c.thread.menu.lists.follow(choice(add));
        c.menu_toggle();
        c.menu_row(2, 1.0);
        assert_eq!(c.thread.menu.lists.page, Page::Models);
        c.take_posts();
        let last = c.thread.menu.lists.page_items() - 1;
        assert_eq!(c.thread.menu.lists.page_action(last), Some(Action::AddModel));
        c.menu_row(last, 2.0);
        c
    }

    fn two() -> serde_json::Value {
        json!([{"id": "tiny", "name": "Tiny", "size": "850 MB"}, {"id": "big", "name": "Big", "size": "1.5 GB"}])
    }

    #[test]
    fn the_add_model_page_lists_each_missing_model_with_its_size_or_one_plain_row() {
        use PageRow::{Item, Line};
        // The Models page ends with a line and the row "Add model".
        let rows_of_models = crate::native::settings_pages::model_rows::rows(&choice(two()));
        assert_eq!(rows_of_models[rows_of_models.len() - 2..], [Line, Item(Action::AddModel)]);
        assert_eq!(Action::AddModel.label(), "Add model");
        // The page lists one row for each model that is not on this Mac, with its size.
        let c = add_page(two());
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Menu, Page::Add));
        assert_eq!(c.thread.menu.lists.page_rows(), [Item(Action::AddKey), Item(Action::AddTool), Item(Action::AddHub), Item(Action::AddFile), Line, Item(Action::AddEntry(0)), Item(Action::AddEntry(1))]);
        let sizes: Vec<(&str, &str)> = c.thread.menu.lists.choice().add_models.iter().map(|a| (a.name.as_str(), a.size.as_str())).collect();
        assert_eq!(sizes, [("Tiny", "850 MB"), ("Big", "1.5 GB")]);
        // A model already on this Mac (it has a row) is not offered again.
        let listed = ModelChoice::from_value(&json!({"modelList": [entry("instant", "device", "ready")], "addModels": [{"id": "tiny", "name": "Tiny", "size": "850 MB"}]}));
        assert_eq!(rows(&listed).len(), 6, "the four ways, a line and one model");
        let mut none = ModelChoice::default();
        assert_eq!(tap(&mut none, 0), None);
    }

    #[test]
    fn the_add_page_ends_after_the_four_ways_when_nothing_is_left_to_download() {
        use PageRow::Item;
        let c = add_page(json!([]));
        assert_eq!(c.thread.menu.lists.page_rows(), [Item(Action::AddKey), Item(Action::AddTool), Item(Action::AddHub), Item(Action::AddFile)], "no line and no note row");
        assert_eq!(c.thread.menu.lists.page_items(), 4);
        assert_eq!(rows(&ModelChoice::default()).len(), 4);
        assert_eq!(rows(&choice(two())).len(), 7, "with models to download the line and their rows stay");
    }

    #[test]
    fn a_removed_built_in_is_listed_with_no_size_and_a_tap_brings_it_back_with_no_ring() {
        use crate::native::model_strip::strip_lists::Icon;
        use crate::native::settings_pages::{add_model::fetch_state::side_text, model_rows::{entry_of, icon_of}};
        let gone = json!([{"id": "claude", "name": "Claude"}, {"id": "tiny", "name": "Tiny", "size": "850 MB"}]);
        let mut c = add_page(gone);
        let choice = c.thread.menu.lists.choice();
        assert_eq!(c.thread.menu.lists.page_rows()[5..], [PageRow::Item(Action::AddEntry(0)), PageRow::Item(Action::AddEntry(1))], "the removed model is listed");
        assert_eq!((choice.add_models[0].name.as_str(), choice.add_models[0].size.as_str()), ("Claude", ""), "its name and no size");
        assert_eq!((side_text(choice, Action::AddEntry(0)), side_text(choice, Action::AddEntry(1))), (String::new(), "850 MB".to_string()), "no '0 MB' and no percent");
        assert_eq!(entry_of(choice, Action::AddEntry(0)).and_then(|e| icon_of(&e)), Some(Icon::Claude), "its own icon");
        c.menu_row(4, 3.0);
        assert_eq!(c.take_posts(), ["get_model_claude"], "one word");
        assert_eq!(c.thread.menu.lists.page, Page::Models, "back on the Models page");
        let choice = c.thread.menu.lists.choice();
        assert!(choice.fetch.percent("claude").is_none() && choice.fetch.hint("claude").is_none(), "no ring and no percent");
        assert!(choice.entries().iter().all(|e| e.state == crate::native::model_strip::model_states::State::Ready), "no row was made up for it");
    }

    #[test]
    fn a_tap_on_add_starts_the_download_and_steps_back_to_models() {
        let mut c = add_page(two());
        c.menu_row(5, 3.0);
        assert_eq!(c.take_posts(), ["get_model_big"], "exactly one word");
        assert_eq!(c.thread.menu.lists.page, Page::Models, "the page steps back to Models");
        let choice = c.thread.menu.lists.choice();
        let at = choice.entries().iter().position(|e| e.id == "big").expect("the model has a row now");
        assert_eq!(mark_of(choice, &choice.entries()[at]), Mark::Ring(0), "the row shows the ring");
        assert_eq!(choice.add_models.len(), 1, "it is no longer offered to add");
        c.handle_message(&json!({"type": "model_progress", "id": "big", "percent": 7}), 4.0);
        let choice = c.thread.menu.lists.choice();
        assert_eq!(mark_of(choice, &choice.entries()[at]), Mark::Ring(7));
        // Up, Down, Return, Space and Esc work on the page as on the others.
        let mut c = add_page(two());
        for _ in 0..5 { c.page_key(125, 5.0); }
        assert_eq!(c.thread.menu.hot, Hot::Row(4), "past the four ways");
        c.page_key(125, 6.0);
        assert_eq!(c.thread.menu.hot, Hot::Row(5));
        c.page_key(126, 7.0);
        c.page_key(36, 8.0);
        assert_eq!((c.take_posts(), c.thread.menu.lists.page), (vec!["get_model_tiny".to_string()], Page::Models), "Return on the lit row");
        let mut c = add_page(two());
        c.page_key(126, 5.0);
        c.page_key(49, 6.0);
        assert_eq!((c.take_posts(), c.thread.menu.lists.page), (vec!["get_model_big".to_string()], Page::Models), "Space too");
        let mut c = add_page(two());
        assert_eq!(c.page_key(53, 9.0), None, "Esc is passed on");
        c.key("cancel", 10.0);
        assert_eq!(c.thread.menu.lists.page, Page::Models, "Esc steps back one page");
        assert!(c.take_posts().is_empty());
    }

    #[test]
    fn without_llama_cpp_both_local_rows_say_so_and_do_nothing() {
        use crate::native::model_strip::strip_sizes::name_width;
        use crate::native::settings_pages::one_model::info_lines::narrow_room as line_room;
        let none = ModelChoice::from_value(&json!({"localRunner": false}));
        assert_eq!(rows(&none)[2..4], [PageRow::Item(Action::Needs(0)), PageRow::Item(Action::Needs(1))]);
        for a in [Action::Needs(0), Action::Needs(1)] { assert!(a.label().ends_with("Needs llama.cpp") && a.is_dim() && name_width(a.label()) <= line_room(), "{}", a.label()); }
        // With llama.cpp, or an older file that says nothing, both rows open their forms.
        for yes in [json!({"localRunner": true}), json!({})] {
            assert_eq!(rows(&ModelChoice::from_value(&yes))[2..4], [PageRow::Item(Action::AddHub), PageRow::Item(Action::AddFile)]);
        }
        // A tap on a Needs row opens nothing and posts nothing.
        let mut c = Controller::new(false);
        c.click_down(0.0);
        c.thread.menu.lists.follow(ModelChoice::from_value(&json!({"modelList": [entry("instant", "device", "ready")], "localRunner": false})));
        c.menu_toggle();
        c.thread.menu.lists.show_add_page();
        c.take_posts();
        for row in [2, 3] { c.menu_row(row, 3.0 + row as f64); }
        assert_eq!(c.thread.menu.lists.page, Page::Add);
        assert!(c.take_posts().is_empty() && c.thread.menu.lists.form.is_none());
    }

    /// The five forms: each opened, with the service stepped to Other for the sixth shape.
    fn forms() -> Vec<(&'static str, Controller)> {
        let open = |row: usize, other: bool| {
            let mut c = add_page(json!([]));
            c.menu_row(row, 3.0);
            if other { for _ in 0..4 { c.page_key_text(124, None, false, 4.0); } }
            c
        };
        let mut hub = open(0, false);
        hub.thread.menu.lists.open_form(Way::Hub);
        let mut file = open(0, false);
        file.thread.menu.lists.open_form(Way::File);
        vec![("key", open(0, false)), ("key other", open(0, true)), ("tool", open(1, false)), ("hub", hub), ("file", file)]
    }

    #[test]
    fn add_is_a_small_pill_at_the_right_on_every_form() {
        use crate::native::model_strip::strip_sizes::{BAR_W, ROWS_X};
        use crate::native::settings_pages::page_sizes::{form_pill, row_rect_of, PILL_H};
        // The model page's Add: the pill every form's Add must not be wider than.
        let one = [PageRow::Fit(100), PageRow::Text(0), PageRow::Foot, PageRow::Button(Action::Add)];
        let model_add = row_rect_of(&one, 0).expect("the model page has an Add pill");
        for (name, c) in forms() {
            let rows = c.thread.menu.lists.page_rows();
            let last = rows.len() - 1;
            let row = row_rect_of(&rows, last).expect("the bar");
            let pill = form_pill(row.2);
            assert!(pill.2 <= model_add.2 && pill.3 == PILL_H && pill.3 < row.3, "{name}: a small pill, no wider than the model page's Add ({} against {})", pill.2, model_add.2);
            assert!(pill.0 + pill.2 <= row.2 && pill.0 > row.2 / 2.0, "{name}: at the right end of the bar");
            assert_eq!(row.0 + row.2, BAR_W - ROWS_X, "{name}: the bar spans the rows");
            let state = c.thread.menu.lists.form_lines();
            assert_eq!(state.len(), rows.len(), "{name}: one line for each row, the state line last");
        }
    }

    #[test]
    fn the_state_line_sits_left_of_add_and_no_form_is_taller() {
        use crate::native::model_strip::strip_sizes::BUTTON_PAD;
        use crate::native::settings_pages::page_sizes::{form_pill, page_h_of, row_rect_of};
        // The heights before the bar, measured on the old forms: a row for each field and one for the state.
        let before = [("key", 174.0), ("key other", 206.0), ("tool", 142.0), ("hub", 110.0), ("file", 110.0)];
        for ((name, c), (old, height)) in forms().into_iter().zip(before) {
            assert_eq!(name, old);
            let rows = c.thread.menu.lists.page_rows();
            assert!(page_h_of(&rows) <= height, "{name}: {} is taller than before ({height})", page_h_of(&rows));
            assert_eq!(page_h_of(&rows), height, "{name}: the bar is one row high, so the form is as tall as it was");
            let pill = form_pill(row_rect_of(&rows, rows.len() - 1).unwrap().2);
            let room = pill.0 - 2.0 * BUTTON_PAD;
            assert!(room > 150.0, "{name}: the state line keeps room at the left of Add ({room})");
        }
    }

    #[test]
    fn the_add_model_page_always_offers_the_ways_to_add() {
        use PageRow::Item;
        assert_eq!((Action::AddKey.label(), Action::AddTool.label()), ("API key", "Command-line tool"));
        // Whatever the list holds, the two ways are the first rows.
        for add in [two(), json!([]), json!([{"id": "claude", "name": "Claude"}])] {
            let c = add_page(add);
            assert_eq!(c.thread.menu.lists.page_rows()[..2], [Item(Action::AddKey), Item(Action::AddTool)]);
            assert_eq!((c.thread.menu.lists.page_action(0), c.thread.menu.lists.page_action(1)), (Some(Action::AddKey), Some(Action::AddTool)));
        }
        assert_eq!(rows(&ModelChoice::default())[..2], [Item(Action::AddKey), Item(Action::AddTool)], "even with no list at all");
        // A tap opens the form and sends nothing; Esc comes back to the page and drops what was typed.
        for (row, title) in [(0, "API key"), (1, "Command-line tool")] {
            let mut c = add_page(json!([]));
            c.menu_row(row, 3.0);
            assert_eq!((c.thread.menu.lists.page, c.thread.menu.lists.page_title()), (Page::Form, title));
            assert!(c.take_posts().is_empty(), "opening a form sends nothing");
            assert_eq!(c.thread.menu.lists.page_items(), if row == 0 { 4 } else { 3 }, "a row for each field and the state row");
            c.page_key_text(48, None, false, 3.5); // the key form's first row is the service; the tool form is at rest until Tab
            c.page_key_text(0, Some('x'), false, 4.0);
            assert!(c.thread.menu.lists.form_lines().iter().any(|l| l.contains('x')), "the letter went in");
            assert_eq!(c.page_key_text(53, None, false, 5.0), None, "Esc is passed on");
            c.escape(6.0);
            assert_eq!(c.thread.menu.lists.page, Page::Add);
            assert!(c.thread.menu.lists.form.is_none(), "the typed text is gone");
            c.menu_row(row, 7.0);
            assert!(c.thread.menu.lists.form_lines().iter().all(|l| !l.contains('x')), "a new form starts empty");
        }
    }
}
