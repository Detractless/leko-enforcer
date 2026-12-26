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

    pub(super) fn open_page() -> (Controller, (f64, f64)) {
        let (mut c, at) = (Controller::new(false), (100.0, 500.0));
        c.click_down(0.0);
        c.thread.menu.hold.press(1000.0, at);
        c.hold_tick(1800.0, at, true);
        assert_eq!(c.thread.menu.lists.open, Open::Menu);
        (c, at)
    }

    /// One of the three pages, open, with the voice's posts drained.
    pub(super) fn page(which: Page) -> (Controller, (f64, f64)) {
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
    pub(super) fn shown(c: &Controller) -> (Open, Page, bool) { (c.thread.menu.lists.open, c.thread.menu.lists.page, c.card.active) }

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
    pub(super) fn models_page() -> (Controller, (f64, f64)) {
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
    fn back_steps_one_page_and_a_click_on_the_chat_shuts_every_page() {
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
        // A click on the thread shuts both pages; the next hold opens Settings.
        // Esc shuts a lone Settings page too.
        let (mut c, _) = open_page();
        c.escape(2000.0);
        assert_eq!((c.thread.menu.lists.open, c.card.active), (Open::Folded, true), "Esc shuts the page and not the column");
        let (mut c, at) = models_page();
        c.outside_click(9.0);
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Menu, Page::Models), "a click in another app leaves the page");
        c.close_menu();
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Folded, Page::Settings));
        c.thread.menu.hold.press(3000.0, at);
        c.hold_tick(3800.0, at, true);
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Menu, Page::Settings), "the next hold opens Settings");
    }

    #[test]
    fn the_model_page_steps_back_to_models_and_the_browse_page_steps_back_to_add() {
        use crate::native::settings_pages::one_model::fixtures::{mixed, models_page as fixture};
        let mut c = fixture(mixed());
        let page = |c: &Controller| c.thread.menu.lists.page;
        for x in [ROWS_X + 3.0, title_x() + 4.0] {
            c.thread.menu.lists.scroll = 0.0;
            c.right_click(Some(1));
            assert_eq!(page(&c), Page::One);
            assert_eq!(c.thread.menu.lists.page_hit(x, 15.0), Some(StripHit::Row(BACK_ROW)), "the arrow and the title are the back area");
            c.menu_row(BACK_ROW, 12.0);
            assert_eq!(page(&c), Page::Models, "back from the model's page lands on Models, not Settings");
        }
        c.thread.menu.lists.show_add_page();
        c.thread.menu.lists.open_browse(20.0);
        assert_eq!(page(&c), Page::Browse);
        c.menu_row(BACK_ROW, 21.0);
        assert_eq!(page(&c), Page::Add, "back from Browse lands on Add model");
        for which in [Page::One, Page::Browse] {
            c.thread.menu.lists.show_models_page();
            if which == Page::One { c.right_click(Some(1)); } else { c.thread.menu.lists.open_browse(30.0); }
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
            assert_eq!(shown(&c).0, Open::Menu, "{which:?}: a click in another app leaves the page");
            c.close_menu();
            assert_eq!(shown(&c).0, Open::Folded, "{which:?}: a click on the chat shuts every page");
            c.thread.menu.lists.show_models_page();
        }
    }

    #[test]
    fn a_click_in_another_app_leaves_every_page_open_where_it_was() {
        use crate::native::settings_pages::add_model::form::form_fields::Way;
        for which in [Page::Settings, Page::Models, Page::Add, Page::One, Page::Browse, Page::Form] {
            let (mut c, _) = models_page();
            match which {
                Page::Settings => c.menu_row(BACK_ROW, 25.0),
                Page::Add => c.thread.menu.lists.show_add_page(),
                Page::One => c.right_click(Some(1)),
                Page::Browse => { c.thread.menu.lists.show_add_page(); c.thread.menu.lists.open_browse(20.0); }
                Page::Form => { c.thread.menu.lists.show_add_page(); c.thread.menu.lists.open_form(Way::Key); c.page_key_text(0, Some('x'), false, 30.0); }
                _ => {}
            }
            c.take_posts();
            let (before, form) = ((shown(&c), c.thread.menu.lists.scroll), c.thread.menu.lists.form.clone());
            assert!(!c.watches_outside(), "{which:?}: no page is watched from outside");
            c.outside_click(50.0);
            c.handle_message(&serde_json::json!({"state": "outside_click"}), 60.0);
            assert_eq!(((shown(&c), c.thread.menu.lists.scroll), c.thread.menu.lists.form.clone()), (before, form), "{which:?}: same page, scroll and text");
            assert!(c.take_posts().is_empty(), "{which:?}: nothing is sent");
        }
    }

    #[test]
    fn escape_the_pill_and_a_click_on_the_chat_still_close_as_before() {
        // Escape steps back one page at a time, then shuts Settings, then the bar.
        let (mut c, _) = models_page();
        c.key("cancel", 7.0);
        assert_eq!(shown(&c), (Open::Menu, Page::Settings, true), "Escape steps back, it skips no page");
        c.key("cancel", 8.0);
        assert_eq!(shown(&c), (Open::Folded, Page::Settings, true), "Escape shuts Settings");
        // A click on the chat above Settings shuts every page.
        let (mut c, _) = models_page();
        c.close_menu();
        assert_eq!(shown(&c), (Open::Folded, Page::Settings, true), "a click on the chat shuts every page");
        // The X and a click on the pill shut the bar; so does a quick tap of the hotkey.
        let (mut c, _) = models_page();
        c.close_click(9.0);
        assert!(!c.card.active, "the X closes the bar");
        let (mut c, _) = models_page();
        c.pointer_down(crate::native::controller::Source::Hotkey, 5000.0);
        c.global_up(5150.0);
        assert!(!c.card.active, "a quick hotkey tap closes the bar");
    }
}

#[cfg(test)]
#[path = "typing_tests/stack_key_tests.rs"]
mod stack_key_tests;
