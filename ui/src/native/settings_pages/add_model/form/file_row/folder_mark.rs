//! The folder mark at the right end of the File row. A click on it opens the Finder window and the
//! file chosen there fills the row in place of what was typed; a closed window changes nothing. The
//! mark's zone is also the room the row's text and its text box leave free at the right.

use super::file_window;
use super::form_fields::Field;
use super::form_state::Phase;
use crate::native::controller::Controller;
use crate::native::model_strip::strip_lists::{Open, Page};
use crate::native::model_strip::strip_sizes::BUTTON_PAD;
use crate::native::settings_pages::page_sizes::row_rect_of;
use crate::native::thread::corner_menu::Hot;

/// The room the mark takes at the right end of the row: its 16 pt box and the 6 pt gap before it.
pub const MARK_ROOM: f64 = 22.0;

/// Where the mark's zone starts, counted from the left of a row `row_w` wide: the text and the box end here.
pub fn zone_start(row_w: f64) -> f64 { row_w - BUTTON_PAD - MARK_ROOM }

/// True when a press `x` points from the row's left is on the mark (or in the gap and edge beside it).
pub fn on_mark(row_w: f64, x: f64) -> bool { x >= zone_start(row_w) }

impl Controller {
    /// A press at bar point `x` on row `i` of the open form: on the folder mark of the File row it
    /// opens the Finder window and gives true (the press is used); anywhere else, or while the form
    /// checks, it gives false and the row acts as it does for any press.
    pub fn form_mark_click(&mut self, i: usize, x: f64) -> bool {
        let lists = &self.thread.menu.lists;
        if lists.page != Page::Form || lists.open != Open::Menu { return false; }
        let on_file = lists.form.as_ref().is_some_and(|f| f.phase != Phase::Checking && f.rows().get(i) == Some(&Field::File));
        let Some(row) = row_rect_of(&lists.page_rows(), i).filter(|_| on_file) else { return false };
        if !on_mark(row.2, x - row.0) { return false; }
        self.form_pick();
        true
    }

    /// Opens the Finder window; a file chosen there fills the File row and the cursor goes to it.
    pub fn form_pick(&mut self) {
        let path = file_window::choose();
        let Some(form) = self.thread.menu.lists.form.as_mut() else { return };
        form.picked(path);
        if let Some(focus) = form.lit() { self.thread.menu.hot = Hot::Row(focus); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::model_states::ModelChoice;
    use crate::native::settings_pages::add_model::form::form_send::ONE_AT_A_TIME;
    use serde_json::json;

    /// The File form, open from the bar's pages.
    fn file_form() -> Controller {
        let mut c = Controller::new(false);
        c.click_down(0.0);
        c.thread.menu.lists.follow(ModelChoice::from_value(&json!({"modelList": [{"id": "instant", "name": "Instant", "group": "device", "state": "ready"}]})));
        c.menu_toggle();
        c.menu_row(2, 1.0);
        let last = c.thread.menu.lists.page_items() - 1;
        c.menu_row(last, 2.0);
        c.menu_row(3, 3.0);
        c.take_posts();
        assert_eq!((c.thread.menu.lists.page, c.thread.menu.lists.page_title()), (Page::Form, "File on this Mac"));
        c
    }

    fn row_of(c: &Controller) -> (f64, f64, f64, f64) { row_rect_of(&c.thread.menu.lists.page_rows(), 0).expect("the File row") }

    fn path_line(c: &Controller) -> String { c.thread.menu.lists.form_lines()[0].clone() }

    #[test]
    fn a_click_on_the_folder_mark_opens_the_file_window_and_the_choice_fills_the_row() {
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|p| p.into_inner());
        let mut c = file_form();
        let row = row_of(&c);
        let (on, beside) = (row.0 + row.2 - BUTTON_PAD - MARK_ROOM / 2.0, row.0 + 100.0);
        assert!(zone_start(row.2) > 150.0 && zone_start(row.2) + MARK_ROOM + BUTTON_PAD == row.2, "the mark is at the right end of the row");
        assert_eq!(c.thread.menu.hot, Hot::None, "the form opens at rest");
        // A press elsewhere in the row is the row's own press: the window stays shut and nothing changes.
        file_window::use_choice(Some(Some("/data/not-asked.gguf".to_string())));
        assert!(!c.form_mark_click(0, beside) && !c.form_mark_click(0, row.0 + row.2 - BUTTON_PAD - MARK_ROOM - 0.5));
        assert!(!c.form_mark_click(1, on), "the Add row has no mark");
        assert_eq!(path_line(&c), "File:", "the row is still empty");
        // A closed window changes nothing, not even the rest.
        file_window::use_choice(Some(None));
        assert!(c.form_mark_click(0, on), "a press on the mark is used");
        assert_eq!((path_line(&c), c.thread.menu.hot, c.thread.menu.lists.form.as_ref().map(|f| f.rest)), ("File:".to_string(), Hot::None, Some(true)));
        // The chosen file fills the row and the cursor goes to it.
        file_window::use_choice(Some(Some("/data/a/model.gguf".to_string())));
        assert!(c.form_mark_click(0, on));
        assert_eq!(path_line(&c), "File: /data/a/model.gguf");
        let form = c.thread.menu.lists.form.as_mut().unwrap();
        assert!(!form.rest && form.take_refill() && !form.take_refill(), "the open box is told once");
        assert_eq!((form.box_field(), form.ready(), c.thread.menu.hot), (Some(Field::File), true, Hot::Row(0)));
        // It takes the place of what was typed, and a closed window then keeps the choice.
        c.thread.menu.lists.form.as_mut().unwrap().paste("/typed/old.gguf");
        file_window::use_choice(Some(Some("/data/b/other.gguf".to_string())));
        assert!(c.form_mark_click(0, on));
        assert_eq!(path_line(&c), "File: /data/b/other.gguf");
        file_window::use_choice(Some(None));
        assert!(c.form_mark_click(0, on));
        assert_eq!(path_line(&c), "File: /data/b/other.gguf", "a closed window keeps the row");
        // While the form checks, the mark does nothing.
        c.thread.menu.lists.form.as_mut().unwrap().phase = Phase::Checking;
        file_window::use_choice(Some(Some("/data/c.gguf".to_string())));
        assert!(!c.form_mark_click(0, on));
        file_window::use_choice(None);
    }
}
