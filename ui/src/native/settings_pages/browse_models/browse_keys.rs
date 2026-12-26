//! How the Browse page takes keys and pasted words. While the real text box is open (`boxed`),
//! it takes every letter, arrow, select all, copy, cut and paste itself; the page keeps only
//! Return (search now, or open the lit row), Esc (step back), Tab and the up and down arrows
//! (move among the rows). With no box open the old way stays: letters and Backspace go into the page.

use super::search_box::one_line;
use crate::native::controller::Controller;
use crate::native::model_strip::strip_lists::Open;
use crate::native::model_strip::strip_lists::Page;
use crate::native::thread::corner_menu::Hot;

const BACKSPACE: u16 = 51;
const RETURN: u16 = 36;
const SPACE: u16 = 49;

impl Controller {
    /// A key on the Browse page. `Some(true)` the page took it, `Some(false)` it is left to the
    /// text box (the key goes on to AppKit), `None` Esc, left to the page to step back.
    pub fn browse_key(&mut self, code: u16, letter: Option<char>, now: f64) -> Option<bool> {
        let hot = self.thread.menu.hot;
        let lists = &mut self.thread.menu.lists;
        if code == RETURN && matches!(hot, Hot::None | Hot::Row(0)) { lists.browse.search_now(now); return Some(true); }
        if lists.browse.boxed {
            // Left, Right and Space belong to the page only while a model row (not the box) is lit.
            let on_row = matches!(hot, Hot::Row(i) if i >= 1);
            let page = matches!(code, RETURN | 76 | 53 | 48 | 125 | 126) || (on_row && matches!(code, 123 | 124 | SPACE));
            return if page { self.page_key(code, now) } else { Some(false) };
        }
        if code == BACKSPACE { lists.browse.backspace(now); return Some(true); }
        if let Some(c) = letter.filter(|c| !c.is_control() && !matches!(code, 36 | 48 | 53 | 76 | 123..=126) && (*c as u32) < 0xF700) {
            lists.browse.type_text(&c.to_string(), now);
            return Some(true);
        }
        self.page_key(code, now)
    }

    /// Pasted text goes into the Browse page as one line of at most 200 characters; false when
    /// that page is not the one shown, or when the real text box is open and pastes by itself.
    pub fn browse_paste(&mut self, text: &str, now: f64) -> bool {
        let lists = &mut self.thread.menu.lists;
        if lists.page != Page::Browse || lists.open != Open::Menu || lists.browse.boxed { return false; }
        lists.browse.type_text(&one_line(text), now);
        true
    }

    /// The text box may have changed: the page takes its words (cut to one line, at most 200
    /// characters). `Some(words)` is what the box must now hold, so a paste with line breaks is
    /// cut in the box too, or a change by the page shows in it.
    pub fn browse_words(&mut self, in_box: &str, now: f64) -> Option<String> {
        self.thread.menu.lists.browse.reconcile(in_box, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::settings_pages::page_sizes::{body_of, row_rect_of};

    /// True when model row `row` of the page lies wholly inside the models' room as scrolled now.
    fn in_view(c: &Controller, row: usize) -> bool {
        let lists = &c.thread.menu.lists;
        let rows = lists.page_rows();
        let (top, view) = body_of(&rows);
        let r = row_rect_of(&rows, row).unwrap();
        r.1 - lists.scroll >= top - 1e-9 && r.1 + r.3 - lists.scroll <= top + view + 1e-9
    }

    #[test]
    fn the_arrow_keys_and_the_wheel_reach_every_model_and_keep_the_lit_row_in_view() {
        // Up to 20 popular models and up to 40 found ones: the most a search asks for.
        for n in [6usize, 20, 40] {
            let mut c = Controller::new(false);
            let lists = &mut c.thread.menu.lists;
            lists.show_models_page();
            lists.open_browse(0.0);
            lists.browse.fill_made_up(n);
            lists.browse.boxed = true;
            assert!(lists.wheel_page(), "{n}: the wheel moves this list, not the thread");
            // Down reaches the box, then every model in turn, each one in view when it is lit.
            let mut seen = Vec::new();
            for step in 0..=n {
                assert_eq!(c.browse_key(125, None, 1.0), Some(true), "{n}: the page takes Down");
                let Hot::Row(i) = c.thread.menu.hot else { panic!("{n}: a row is lit after Down") };
                assert_eq!(i, step, "{n}: Down moves one row at a time");
                if i >= 1 { assert!(in_view(&c, i), "{n}: row {i} is lit and in view at scroll {}", c.thread.menu.lists.scroll); seen.push(i); }
            }
            assert_eq!(seen, (1..=n).collect::<Vec<_>>(), "{n}: every model was reached");
            // One more Down goes round to the box; Up from there goes to the last model, in view.
            c.browse_key(125, None, 1.0);
            assert_eq!(c.thread.menu.hot, Hot::Row(0));
            c.browse_key(126, None, 1.0);
            assert_eq!(c.thread.menu.hot, Hot::Row(n));
            assert!(in_view(&c, n), "{n}: the last model is in view after Up from the top");
            for want in (1..n).rev() {
                c.browse_key(126, None, 1.0);
                assert_eq!(c.thread.menu.hot, Hot::Row(want));
                assert!(in_view(&c, want), "{n}: Up keeps row {want} in view");
            }
            // The wheel reaches every model too: a turn at a time, each model is in view at some turn,
            // and the end of the list is the end of the models.
            let lists = &mut c.thread.menu.lists;
            lists.scroll = 0.0;
            let mut shown = std::collections::BTreeSet::new();
            for _ in 0..(n * 4) {
                for row in 1..=n { if in_view(&c, row) { shown.insert(row); } }
                c.thread.menu.lists.scroll_by(20.0);
            }
            assert_eq!(shown.len(), n, "{n}: wheeling down shows every model: {shown:?}");
            let lists = &mut c.thread.menu.lists;
            assert_eq!(lists.scroll, n as f64 * 46.0 - 230.0, "{n}: the wheel stops at the end of the models");
            lists.scroll_by(-1.0e6);
            assert_eq!(lists.scroll, 0.0, "{n}: and at the top");
        }
    }
}
