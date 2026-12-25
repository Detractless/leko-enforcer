//! How the open Settings page takes the keys and shuts. Up and Down move the lit row among the
//! tappable rows (the line has no number, so it is skipped), Return or Space acts on the lit
//! row, Esc goes on to step back or shut the page and every other key is swallowed. With the
//! mouse the back button (`StripLists::back_area`) steps back one page, a click on any other
//! empty spot does nothing, and a hold on the empty top row shuts every page (`hold_tick`).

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
        let n = self.thread.menu.lists.page_items().max(1);
        let lit = if let Hot::Row(i) = self.thread.menu.hot { Some(i).filter(|i| *i < n) } else { None };
        match code {
            KEY_DOWN | KEY_UP => {
                let to = if code == KEY_DOWN { lit.map_or(0, |i| (i + 1) % n) } else { lit.map_or(n - 1, |i| (i + n - 1) % n) };
                self.thread.menu.hot = Hot::Row(to);
                self.thread.menu.lists.reveal_row(to);
            }
            KEY_RETURN | KEY_ENTER | KEY_SPACE => { if let Some(i) = lit { self.menu_row(i, now); } }
            123 | 124 => self.side_key(code, lit), // Left steps back from a model's pages; Right opens the lit model's page
            53 => return None,
            _ => {}
        }
        Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::strip_lists::{Open, Page};
    use crate::native::model_strip::strip_lists::BACK_ROW;
    use crate::native::model_strip::strip_sizes::{name_width, StripHit, BAR_W, ROWS_X, STRIP_H};
    use crate::native::settings_pages::page_sizes::{line_rects_of, page_h_of, title_x};

    fn open_page() -> (Controller, (f64, f64)) {
        let (mut c, at) = (Controller::new(false), (100.0, 500.0));
        c.click_down(0.0);
        c.thread.menu.hold.press(1000.0, at);
        c.hold_tick(1800.0, at, true);
        assert_eq!(c.thread.menu.lists.open, Open::Menu);
        (c, at)
    }

    /// One of the three pages, open, with the voice's posts drained.
    fn page(which: Page) -> (Controller, (f64, f64)) {
        let (mut c, at) = if which == Page::Settings { open_page() } else { models_page() };
        if which == Page::Add { c.thread.menu.lists.show_add_page(); }
        c.take_posts();
        (c, at)
    }

    const PAGES: [Page; 3] = [Page::Settings, Page::Models, Page::Add];

    /// A press at bar point (x, y) as the app routes it on an open page: the back button steps
    /// back, the empty top row starts the hold, every other empty spot does nothing.
    fn press(c: &mut Controller, x: f64, y: f64, now: f64) {
        match c.thread.menu.lists.page_hit(x, y) {
            Some(StripHit::Row(i)) => c.menu_row(i, now),
            Some(StripHit::Empty) if y < STRIP_H => { c.bar_click(); c.thread.menu.hold.press(now, (x, y)); }
            _ => {}
        }
    }

    /// What a page shows: the list state, the page and whether the column is still open.
    fn shown(c: &Controller) -> (Open, Page, bool) { (c.thread.menu.lists.open, c.thread.menu.lists.page, c.card.active) }

    #[test]
    fn the_arrow_and_the_word_step_back_one_page_and_from_settings_shut_the_page() {
        let mut widths = Vec::new();
        for which in PAGES {
            let (c, _) = page(which);
            let lists = &c.thread.menu.lists;
            let (b, word) = (lists.back_area(), lists.page_title());
            assert_eq!((b.0, b.1, b.3), (ROWS_X, 0.0, STRIP_H), "{which:?}: from the rows' left edge, the full height of the top row");
            assert_eq!(b.0 + b.2, title_x() + name_width(word) + 8.0, "{which:?}: 8 points past the end of the word, measured");
            widths.push(b.2);
            // The arrow, the gap between arrow and word, the word, and the very corners of the area are all the back button.
            for (x, y) in [(b.0, 0.0), (b.0 + 3.0, 15.0), (title_x() - 3.0, 20.0), (title_x() + 4.0, 15.0), (b.0 + b.2 - 0.1, STRIP_H - 0.1)] {
                assert_eq!(lists.page_hit(x, y), Some(StripHit::Row(BACK_ROW)), "{which:?} ({x}, {y})");
            }
            // Just outside it is an empty spot.
            for (x, y) in [(b.0 - 0.1, 15.0), (b.0 + b.2, 15.0), (b.0 + b.2 + 30.0, 0.0), (BAR_W - 20.0, 15.0)] {
                assert_eq!(lists.page_hit(x, y), Some(StripHit::Empty), "{which:?} ({x}, {y})");
            }
            assert_eq!(lists.page_hit(b.0 + 3.0, STRIP_H + 0.5), Some(StripHit::Empty), "{which:?}: the area is the top row only");
        }
        assert_eq!(page(Page::Settings).0.thread.menu.lists.page_items(), 4, "the arrow is no row of the page");
        assert!(widths[0] > widths[1] && widths[2] > widths[1], "the area follows the word: Settings and Add model are longer than Models: {widths:?}");
        // The arrow and the word each step back one page; Settings shuts the page and keeps the column.
        for x in [ROWS_X + 3.0, title_x() + 4.0] {
            let (mut c, _) = page(Page::Add);
            press(&mut c, x, 15.0, 5.0);
            assert_eq!(shown(&c), (Open::Menu, Page::Models, true), "Add model goes back to Models");
            press(&mut c, x, 15.0, 6.0);
            assert_eq!(shown(&c), (Open::Menu, Page::Settings, true), "Models goes back to Settings");
            assert_eq!(c.thread.menu.hot, Hot::None, "the arrow is never lit");
            press(&mut c, x, 15.0, 7.0);
            assert_eq!(shown(&c), (Open::Folded, Page::Settings, true), "Settings shuts the page and the column stays");
            assert!(c.take_posts().is_empty(), "no word is sent");
        }
    }

    #[test]
    fn a_click_on_an_empty_spot_changes_nothing_on_any_page() {
        for which in PAGES {
            let (mut c, at) = page(which);
            let (lists, before) = (c.thread.menu.lists.clone(), shown(&c));
            let rows = lists.page_rows();
            let line = line_rects_of(&rows).first().map(|l| (l.0 + 10.0, l.1));
            let b = lists.back_area();
            let mut spots = vec![(b.0 + b.2 + 0.5, 15.0), (BAR_W - 20.0, 15.0), (1.0, 15.0), (100.0, STRIP_H + 1.0), (1.0, 60.0), (BAR_W - 1.0, 60.0), (100.0, page_h_of(&rows) - 1.0)];
            spots.extend(line);
            for (x, y) in spots {
                assert_eq!(lists.page_hit(x, y), Some(StripHit::Empty), "{which:?} ({x}, {y}) is an empty spot");
                press(&mut c, x, y, 3000.0);
                c.thread.menu.hold.release(3050.0);
                c.hold_tick(4000.0, at, true);
                assert_eq!((shown(&c), c.thread.menu.lists.scroll), (before, lists.scroll), "{which:?} ({x}, {y}): no page shuts or changes");
                assert_eq!(c.thread.menu.hot, Hot::None);
                assert!(c.take_posts().is_empty(), "{which:?} ({x}, {y}): no word is sent");
            }
        }
    }

    #[test]
    fn a_hold_on_the_top_row_shuts_the_pages_once_and_a_longer_hold_does_not_open_them_again() {
        use crate::native::thread::corner_menu::{HOLD_MS, HOLD_SLOP, HOLD_WAIT_MS};
        let full = HOLD_WAIT_MS + HOLD_MS;
        for which in PAGES {
            let top = (BAR_W - 20.0, 15.0);
            // A short press that is let go early, and one that slides more than the slop, change nothing.
            let (mut c, _) = page(which);
            press(&mut c, top.0, top.1, 1000.0);
            c.hold_tick(1000.0 + 300.0, top, true);
            c.thread.menu.hold.release(1000.0 + full - 100.0);
            c.hold_tick(1000.0 + full, top, true);
            c.hold_tick(1000.0 + full + 500.0, top, true);
            assert_eq!(shown(&c), (Open::Menu, which, true), "{which:?}: an early release changes nothing");
            press(&mut c, top.0, top.1, 3000.0);
            c.hold_tick(3000.0 + 400.0, (top.0 + HOLD_SLOP + 1.0, top.1), true);
            c.hold_tick(3000.0 + full + 100.0, (top.0 + HOLD_SLOP + 1.0, top.1), true);
            assert_eq!(shown(&c), (Open::Menu, which, true), "{which:?}: a press that slides past the slop is no hold");
            // A press held the whole time shuts every page, only at the end of it.
            press(&mut c, top.0, top.1, 5000.0);
            c.hold_tick(5000.0 + full - 1.0, top, true);
            assert_eq!(shown(&c), (Open::Menu, which, true), "{which:?}: not yet");
            c.hold_tick(5000.0 + full, (top.0 + HOLD_SLOP - 1.0, top.1), true);
            assert_eq!(shown(&c), (Open::Folded, Page::Settings, true), "{which:?}: every page is shut and the column stays");
            // Held on for 2 seconds more: nothing opens again and nothing starts listening.
            for more in [16.0, 300.0, 800.0, 1500.0, 2000.0] { c.hold_tick(5000.0 + full + more, top, true); }
            assert_eq!(shown(&c), (Open::Folded, Page::Settings, true), "{which:?}: the hold is spent");
            assert!(c.take_posts().is_empty(), "{which:?}: nothing is sent, so nothing listens");
            assert!(!c.thread.menu.hold.active(9000.0), "{which:?}: no hold is left running");
            // The next hold on the bar opens Settings again.
            c.thread.menu.hold.press(9000.0, top);
            c.hold_tick(9000.0 + full, top, true);
            assert_eq!(shown(&c), (Open::Menu, Page::Settings, true), "{which:?}: the next hold opens Settings");
        }
    }

    /// The open Settings page with a written list in the settings, then a tap on "Models".
    fn models_page() -> (Controller, (f64, f64)) {
        let (mut c, at) = open_page();
        let entry = |id: &str, group: &str, state: &str| serde_json::json!({"id": id, "name": id, "group": group, "state": state});
        let list = serde_json::json!({"modelList": [entry("instant", "device", "missing"), entry("claude", "tool", "ready"), entry("gemini", "tool", "connect"), entry("codex", "tool", "ready")]});
        c.thread.menu.lists.follow(crate::native::model_strip::strip_lists::ModelChoice::from_value(&list));
        c.menu_row(2, 5.0);
        assert_eq!(c.take_posts(), ["check_models"], "opening the page asks the voice to look again");
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Menu, Page::Models));
        (c, at)
    }

    #[test]
    fn back_steps_one_page_and_a_click_outside_shuts_every_page() {
        // The back button steps back, and a row is still a row.
        let (mut c, _) = models_page();
        assert_eq!(c.thread.menu.lists.page_hit(20.0, 15.0), Some(StripHit::Row(BACK_ROW)));
        assert_eq!(c.thread.menu.lists.page_hit(100.0, 40.0), Some(StripHit::Row(0)), "a row is still a row");
        c.menu_row(BACK_ROW, 6.0);
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page, c.card.active), (Open::Menu, Page::Settings, true), "one step back, Settings stays");
        // Esc on Add model steps back to Models, then Settings, and shuts the page the third time.
        let (mut c, _) = page(Page::Add);
        c.key("cancel", 6.5);
        assert_eq!(c.thread.menu.lists.page, Page::Models, "Esc on Add model steps back to Models");
        // Esc steps back first and shuts the page the second time.
        let (mut c, _) = models_page();
        c.key("cancel", 7.0);
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Menu, Page::Settings));
        c.key("cancel", 8.0);
        assert_eq!((c.thread.menu.lists.open, c.card.active), (Open::Folded, true));
        // A click on the thread and a click in another app shut both pages; the next hold opens Settings.
        // Esc shuts a lone Settings page too.
        let (mut c, _) = open_page();
        c.escape(2000.0);
        assert_eq!((c.thread.menu.lists.open, c.card.active), (Open::Folded, true), "Esc shuts the page and not the column");
        for outside in [false, true] {
            let (mut c, at) = models_page();
            if outside { c.outside_click(9.0); } else { c.close_menu(); }
            assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Folded, Page::Settings), "outside {outside}");
            c.thread.menu.hold.press(3000.0, at);
            c.hold_tick(3800.0, at, true);
            assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Menu, Page::Settings), "the next hold opens Settings, outside {outside}");
        }
    }

    #[test]
    fn the_model_page_steps_back_to_models_and_the_info_page_steps_back_to_the_model() {
        use crate::native::settings_pages::one_model::fixtures::{mixed, models_page as fixture};
        let mut c = fixture(mixed());
        let page = |c: &Controller| c.thread.menu.lists.page;
        for x in [ROWS_X + 3.0, title_x() + 4.0] {
            c.thread.menu.lists.scroll = 0.0;
            c.right_click(Some(1));
            c.menu_row(0, 10.0);
            assert_eq!(page(&c), Page::Info);
            c.menu_row(BACK_ROW, 11.0);
            assert_eq!(page(&c), Page::One, "back from the info page lands on the model's page");
            assert_eq!(c.thread.menu.lists.page_hit(x, 15.0), Some(StripHit::Row(BACK_ROW)), "the arrow and the title are the back area");
            c.menu_row(BACK_ROW, 12.0);
            assert_eq!(page(&c), Page::Models, "back from the model's page lands on Models, not Settings");
        }
        for which in [Page::One, Page::Info] {
            c.right_click(Some(1));
            if which == Page::Info { c.menu_row(0, 30.0); }
            let before = (shown(&c), c.thread.menu.lists.scroll);
            press(&mut c, 1.0, 60.0, 3000.0);
            c.thread.menu.hold.release(3050.0);
            assert_eq!((shown(&c), c.thread.menu.lists.scroll), before, "{which:?}: an empty spot changes nothing");
            let top = (BAR_W - 20.0, 15.0);
            c.thread.menu.hold.press(5000.0, top);
            c.hold_tick(9000.0, top, true);
            assert_eq!(shown(&c).0, Open::Folded, "{which:?}: a hold shuts every page");
            c.thread.menu.lists.show_models_page();
            c.right_click(Some(1));
            c.outside_click(9.0);
            assert_eq!(shown(&c).0, Open::Folded, "{which:?}: a click in another app shuts every page");
            c.thread.menu.lists.show_models_page();
        }
    }

    #[test]
    fn the_right_arrow_opens_the_model_page_and_the_keys_reach_get_info_and_remove() {
        let (mut c, _) = models_page();
        let (page, lit) = (|c: &Controller| c.thread.menu.lists.page, |c: &Controller| c.thread.menu.hot);
        assert_eq!((c.page_key(124, 1.0), page(&c)), (Some(true), Page::Models), "Right with no row lit opens nothing");
        for (code, t) in [(125, 2.0), (125, 3.0), (124, 4.0)] { c.page_key(code, t); }
        assert_eq!((page(&c), lit(&c)), (Page::One, Hot::None), "Right on the lit row opens that model's page");
        for (code, t) in [(125, 5.0), (125, 6.0)] { c.page_key(code, t); }
        assert_eq!(lit(&c), Hot::Row(1), "Down moves from Get info to Remove");
        for (code, t) in [(126, 7.0), (36, 8.0)] { c.page_key(code, t); }
        assert_eq!(page(&c), Page::Info, "Return on Get info opens the info page");
        c.page_key(123, 9.0);
        assert_eq!(page(&c), Page::One, "Left steps back from the info page");
        c.page_key(126, 10.0);
        c.page_key(49, 11.0);
        assert_eq!((c.take_posts().last().cloned(), page(&c)), (Some("remove_model_claude".to_string()), Page::Models), "Space acts on Remove");
    }

    #[test]
    fn keys_work_on_the_models_page_as_on_settings() {
        let (mut c, _) = models_page();
        let lit = |c: &Controller| c.thread.menu.hot;
        c.page_key(125, 1.0);
        assert_eq!(lit(&c), Hot::Row(0));
        c.page_key(125, 2.0);
        assert_eq!(lit(&c), Hot::Row(1), "Down skips the line between the on-device model and the tools");
        assert_eq!(c.page_key(36, 3.0), Some(true));
        assert_eq!(c.take_posts(), ["hide_model_claude"], "Return acts like a tap");
        c.page_key(49, 4.0);
        assert_eq!(c.take_posts(), ["show_model_claude"], "Space too");
        c.page_key(125, 5.0);
        c.page_key(76, 6.0);
        assert_eq!(c.take_posts(), ["connect_model_gemini"]);
        c.page_key(126, 7.0);
        c.page_key(126, 8.0);
        c.page_key(126, 9.0);
        assert_eq!(lit(&c), Hot::Row(4), "Up wraps to the last row, Add model");
        c.page_key(125, 9.5);
        c.page_key(36, 9.7);
        assert_eq!(c.take_posts(), ["get_model_instant"], "Return on the download mark asks for the download");
        c.page_key(126, 9.8);
        c.page_key(36, 10.0);
        assert!(c.take_posts().is_empty() && c.thread.menu.lists.page == Page::Add, "Add model opens its page and sends nothing");
        c.key("cancel", 10.5);
        assert_eq!(c.thread.menu.lists.page, Page::Models, "Esc steps back from Add model to Models");
        assert_eq!(c.page_key(53, 11.0), None, "Esc is passed on, and steps back");
        c.key("cancel", 12.0);
        assert_eq!(c.thread.menu.lists.page, Page::Settings);
        for code in [0u16, 12, 51] { assert_eq!(c.page_key(code, 13.0), Some(true), "other keys are swallowed here too"); }
    }

    #[test]
    fn arrow_keys_move_the_lit_row_return_acts_on_it_and_esc_shuts() {
        let (mut c, _) = open_page();
        let lit = |c: &Controller| c.thread.menu.hot;
        assert_eq!(c.page_key(125, 1.0), Some(true));
        assert_eq!(lit(&c), Hot::Row(0), "Down lights Mute voice first");
        c.page_key(125, 2.0);
        assert_eq!(lit(&c), Hot::Row(1), "the next row is Time style");
        c.page_key(125, 2.5);
        assert_eq!(lit(&c), Hot::Row(2), "then Models");
        c.page_key(125, 2.7);
        assert_eq!(lit(&c), Hot::Row(3), "then Exit: the line is skipped");
        c.page_key(125, 3.0);
        assert_eq!(lit(&c), Hot::Row(0), "it wraps");
        c.page_key(126, 4.0);
        assert_eq!(lit(&c), Hot::Row(3), "Up wraps the other way");
        for at in [4.5, 4.8, 5.0] { c.page_key(126, at); }
        assert_eq!(lit(&c), Hot::Row(0));
        assert_eq!(c.thread.menu.lists.page_items(), 4, "the back arrow is no row: Up from Mute voice lands on Exit, never on the arrow");
        c.page_key(126, 5.5);
        assert!(lit(&c) == Hot::Row(3) && lit(&c) != Hot::Row(BACK_ROW));
        c.page_key(125, 5.7);
        // Return and Space act on the lit row; the page stays open on Mute voice.
        assert_eq!(c.page_key(36, 6.0), Some(true));
        assert_eq!(c.take_posts(), ["mute_on"]);
        assert_eq!(c.page_key(49, 7.0), Some(true));
        assert_eq!(c.take_posts(), ["mute_off"]);
        assert_eq!(c.thread.menu.lists.open, Open::Menu);
        // Any other key is swallowed and does nothing.
        for code in [0u16, 12, 51, 123, 124] { assert_eq!(c.page_key(code, 8.0), Some(true), "key {code}"); }
        assert!(c.take_posts().is_empty() && lit(&c) == Hot::Row(0));
        // Return on Exit shuts the bar to the pill: the one word Esc sends, nothing that ends the app.
        for at in [8.5, 9.0, 9.5] { c.page_key(125, at); }
        c.page_key(76, 10.0);
        assert_eq!(c.take_posts(), ["card_dismiss", "thread_end"]);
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
