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
