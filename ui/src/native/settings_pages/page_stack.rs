//! How the open Settings page takes the keys and shuts. Up and Down move the lit row among the
//! tappable rows (the line has no number, so it is skipped), Return or Space acts on the lit
//! row, Esc goes on to shut the page and every other key is swallowed. The mouse shuts the page
//! with a press off its rows, which `close_menu` does; the page is never a place a hold starts.

use super::page_rows::item_count;
use crate::native::controller::Controller;
use crate::native::thread::corner_menu::Hot;

const KEY_RETURN: u16 = 36;
const KEY_ENTER: u16 = 76;
const KEY_SPACE: u16 = 49;
const KEY_DOWN: u16 = 125;
const KEY_UP: u16 = 126;

impl Controller {
    /// A key while the page shows: `Some(true)` when the page takes it, `None` when it does not
    /// (Esc, or a page that is not open), so the key goes on to shut the page.
    pub fn page_key(&mut self, code: u16, now: f64) -> Option<bool> {
        if !self.thread.menu.lists.settings() { return None; }
        let n = item_count();
        let lit = if let Hot::Row(i) = self.thread.menu.hot { Some(i) } else { None };
        match code {
            KEY_DOWN => self.thread.menu.hot = Hot::Row(lit.map_or(0, |i| (i + 1) % n)),
            KEY_UP => self.thread.menu.hot = Hot::Row(lit.map_or(n - 1, |i| (i + n - 1) % n)),
            KEY_RETURN | KEY_ENTER | KEY_SPACE => { if let Some(i) = lit { self.menu_row(i, now); } }
            53 => return None,
            _ => {}
        }
        Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::strip_lists::Open;
    use crate::native::settings_pages::page_sizes::{hit, line_rects, row_rect};
    use crate::native::model_strip::strip_sizes::StripHit;

    fn open_page() -> (Controller, (f64, f64)) {
        let (mut c, at) = (Controller::new(false), (100.0, 500.0));
        c.click_down(0.0);
        c.thread.menu.hold.press(1000.0, at);
        c.hold_tick(1800.0, at, true);
        assert_eq!(c.thread.menu.lists.open, Open::Menu);
        (c, at)
    }

    #[test]
    fn a_press_off_the_rows_shuts_the_page_and_holding_it_does_not_open_it_again() {
        // Every press off a row (the title, the line, the gaps, the corners) is an empty hit, which shuts the page.
        let line = line_rects()[0];
        let offs = [(20.0, 15.0), (300.0, 15.0), (100.0, line.1), (100.0, 70.0), (100.0, 115.0), (346.0, 100.0)];
        for (x, y) in offs { assert_eq!(hit(x, y), Some(StripHit::Empty), "({x}, {y}) takes no click"); }
        for (x, y) in offs {
            let (mut c, at) = open_page();
            c.close_menu();
            assert!(!c.thread.menu.is_open() && c.card.active, "({x}, {y}): shut, the column stays");
            // The press that shut it starts no hold, so holding on opens nothing 550 ms later.
            for now in [1900.0, 2300.0, 2600.0, 3500.0] { c.hold_tick(now, at, true); }
            assert_eq!(c.thread.menu.lists.open, Open::Folded, "no way of shutting it opens the model list or the page again");
            assert!(c.take_posts().iter().all(|p| !p.starts_with("ptt") && !p.starts_with("model")), "and nothing starts listening");
        }
        // A click on the thread, a click in another app and Esc shut it too, and leave the column.
        let (mut c, _) = open_page();
        c.outside_click(2000.0);
        assert_eq!((c.thread.menu.is_open(), c.card.active), (false, true));
        let (mut c, _) = open_page();
        c.escape(2000.0);
        assert_eq!((c.thread.menu.lists.open, c.card.active), (Open::Folded, true), "Esc shuts the page and not the model list");
        // A row's own click area is a row: a tap there does not shut the page.
        let mute = row_rect(0);
        assert_eq!(hit(mute.0 + 10.0, mute.1 + 10.0), Some(StripHit::Row(0)));
    }

    #[test]
    fn arrow_keys_move_the_lit_row_return_acts_on_it_and_esc_shuts() {
        let (mut c, _) = open_page();
        let lit = |c: &Controller| c.thread.menu.hot;
        assert_eq!(c.page_key(125, 1.0), Some(true));
        assert_eq!(lit(&c), Hot::Row(0), "Down lights Mute voice first");
        c.page_key(125, 2.0);
        assert_eq!(lit(&c), Hot::Row(1), "the next row is Exit: the line is skipped");
        c.page_key(125, 3.0);
        assert_eq!(lit(&c), Hot::Row(0), "it wraps");
        c.page_key(126, 4.0);
        assert_eq!(lit(&c), Hot::Row(1), "Up wraps the other way");
        c.page_key(126, 5.0);
        assert_eq!(lit(&c), Hot::Row(0));
        // Return and Space act on the lit row; the page stays open on Mute voice.
        assert_eq!(c.page_key(36, 6.0), Some(true));
        assert_eq!(c.take_posts(), ["mute_on"]);
        assert_eq!(c.page_key(49, 7.0), Some(true));
        assert_eq!(c.take_posts(), ["mute_off"]);
        assert_eq!(c.thread.menu.lists.open, Open::Menu);
        // Any other key is swallowed and does nothing.
        for code in [0u16, 12, 51, 123, 124] { assert_eq!(c.page_key(code, 8.0), Some(true), "key {code}"); }
        assert!(c.take_posts().is_empty() && lit(&c) == Hot::Row(0));
        // Return on Exit sends the one word and closes the card.
        c.page_key(125, 9.0);
        c.page_key(76, 10.0);
        assert_eq!(c.take_posts().iter().filter(|p| *p == "app_exit").count(), 1);
        assert!(!c.card.active);
        // With nothing lit Return does nothing; Esc is not taken, so it goes on to shut the page.
        let (mut c, _) = open_page();
        assert_eq!(c.page_key(36, 1.0), Some(true));
        assert!(c.take_posts().is_empty());
        assert_eq!(c.page_key(53, 2.0), None, "Esc is passed on");
        c.key("cancel", 3.0);
        assert!(!c.thread.menu.is_open() && c.card.active, "Esc shuts the page and keeps the column");
        assert_eq!(c.page_key(125, 4.0), None, "a shut page takes no keys, so they go back to where they were");
    }
}
