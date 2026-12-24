//! How the open Settings page takes the keys and shuts. Up and Down move the lit row among the
//! tappable rows (the line has no number, so it is skipped), Return or Space acts on the lit
//! row, Esc goes on to shut the page and every other key is swallowed. The mouse shuts the page
//! with a press off its rows, which `close_menu` does; the page is never a place a hold starts.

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
        let offs = [(20.0, 15.0), (300.0, 15.0), (100.0, line.1), (100.0, 102.0), (100.0, 145.0), (346.0, 120.0)];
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

    /// The open Settings page with a written list in the settings, then a tap on "Models".
    fn models_page() -> (Controller, (f64, f64)) {
        let (mut c, at) = open_page();
        let entry = |id: &str, group: &str, state: &str| serde_json::json!({"id": id, "name": id, "group": group, "state": state});
        let list = serde_json::json!({"modelList": [entry("instant", "device", "missing"), entry("claude", "tool", "ready"), entry("gemini", "tool", "connect"), entry("codex", "tool", "ready")]});
        c.thread.menu.lists.follow(crate::native::model_strip::strip_lists::ModelChoice::from_value(&list));
        c.menu_row(1, 5.0);
        assert_eq!(c.take_posts(), ["check_models"], "opening the page asks the voice to look again");
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Menu, Page::Models));
        (c, at)
    }

    #[test]
    fn back_steps_one_page_and_a_click_outside_shuts_every_page() {
        use crate::native::model_strip::strip_lists::BACK_ROW;
        // The arrow and a press on the title row step back; a press on the Settings title shuts the page.
        let (mut c, _) = models_page();
        for (x, y) in [(20.0, 15.0), (300.0, 15.0)] { assert_eq!(c.thread.menu.lists.page_hit(x, y), Some(StripHit::Row(BACK_ROW)), "({x}, {y})"); }
        assert_eq!(c.thread.menu.lists.page_hit(100.0, 40.0), Some(StripHit::Row(0)), "a row is still a row");
        c.menu_row(BACK_ROW, 6.0);
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page, c.card.active), (Open::Menu, Page::Settings, true), "one step back, Settings stays");
        assert_eq!(c.thread.menu.lists.page_hit(20.0, 15.0), Some(StripHit::Empty), "on Settings the title is not a back arrow");
        // Esc steps back first and shuts the page the second time.
        let (mut c, _) = models_page();
        c.key("cancel", 7.0);
        assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Menu, Page::Settings));
        c.key("cancel", 8.0);
        assert_eq!((c.thread.menu.lists.open, c.card.active), (Open::Folded, true));
        // A click on the thread and a click in another app shut both pages; the next hold opens Settings.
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
        assert_eq!(lit(&c), Hot::Row(1), "the next row is Models");
        c.page_key(125, 2.5);
        assert_eq!(lit(&c), Hot::Row(2), "then Exit: the line is skipped");
        c.page_key(125, 3.0);
        assert_eq!(lit(&c), Hot::Row(0), "it wraps");
        c.page_key(126, 4.0);
        assert_eq!(lit(&c), Hot::Row(2), "Up wraps the other way");
        c.page_key(126, 4.5);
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
        // Return on Exit shuts the bar to the pill: the one word Esc sends, nothing that ends the app.
        c.page_key(125, 8.5);
        c.page_key(125, 9.0);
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
