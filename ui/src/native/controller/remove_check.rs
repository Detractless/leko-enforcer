//! The "Sure?" step of "Remove" on a model's page. The first click or Return only arms it (the
//! pill reads "Sure?" at the same size); the second removes. It takes no click for the first
//! 0.4 s, and it turns back by itself after 4 s, on Escape, on the back arrow, on a press anywhere
//! else on the card and when the page is left (those last four live in `StripLists`).

use super::Controller;
use crate::native::settings_pages::one_model::option_rows::{SURE_LIFE_MS, SURE_WAIT_MS};
use crate::native::settings_pages::page_rows::Action;

impl Controller {
    /// A tap on a lit "Remove": the first one only arms it ("Sure?"); true when this tap is the
    /// second one, at least `SURE_WAIT_MS` later and before `SURE_LIFE_MS` ran out, and removes.
    pub(crate) fn sure_tap(&mut self, now: f64) -> bool {
        let one = &mut self.thread.menu.lists.one;
        match one.armed {
            Some(at) if now < at + SURE_LIFE_MS => now >= at + SURE_WAIT_MS,
            _ => { one.armed = Some(now); false }
        }
    }

    /// A press on the card that is not on "Remove" (`row` is the row it hit, if any) turns "Sure?" back.
    pub fn press_elsewhere(&mut self, row: Option<usize>) {
        let lists = &mut self.thread.menu.lists;
        if row.is_none_or(|i| lists.page_action(i) != Some(Action::Remove)) { lists.one.armed = None; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::model_strip::strip_lists::{Open, Page, BACK_ROW};
    use crate::native::settings_pages::one_model::fixtures::{mixed, models_page};
    use crate::native::thread::corner_menu::Hot;

    /// Claude's page (Claude is ready and not the last model), "Remove" the one lit-able button.
    fn page() -> Controller {
        let mut c = models_page(mixed());
        c.right_click(Some(1));
        c
    }

    /// The words sent since the last call, without the voice's own `check_models`.
    fn sent(c: &mut Controller) -> Vec<String> { c.take_posts().into_iter().filter(|w| w != "check_models").collect() }

    fn sure(c: &Controller) -> bool { c.thread.menu.lists.is_sure() }

    fn on_page(c: &Controller) -> (Page, Option<&str>) { (c.thread.menu.lists.page, c.thread.menu.lists.one.id.as_deref()) }

    /// A click at `at` that must only ask: nothing is sent and the page stays.
    fn only_asks(c: &mut Controller, at: f64, why: &str) {
        c.menu_row(0, at);
        assert!(sent(c).is_empty() && sure(c), "{why}: the click only asks");
        assert_eq!(on_page(c), (Page::One, Some("claude")), "{why}: the page stays open");
    }

    #[test]
    fn the_first_click_on_remove_only_asks_and_the_second_removes() {
        // A click: "Sure?" at the same size, nothing sent, nothing removed.
        let mut c = page();
        let rows = format!("{:?}", c.thread.menu.lists.page_rows());
        assert!(!sure(&c), "the page opens as Remove");
        c.menu_row(0, 1000.0);
        assert!(sent(&mut c).is_empty(), "the first click sends no word");
        assert!(sure(&c), "the first click turns Remove into Sure?");
        assert_eq!(on_page(&c), (Page::One, Some("claude")), "the page stays on the model");
        assert_eq!(format!("{:?}", c.thread.menu.lists.page_rows()), rows, "the pill keeps its place and size");
        c.menu_row(0, 1500.0);
        assert_eq!(sent(&mut c), ["remove_model_claude"], "the second click removes, as one click did before");
        assert_eq!((c.thread.menu.lists.page, c.thread.menu.lists.open), (Page::Models, Open::Menu));
        assert!(!sure(&c) && c.thread.menu.lists.one.armed.is_none(), "nothing stays armed");

        // Return on the lit button does the same two steps.
        let mut c = page();
        c.page_key(125, 10.0);
        assert_eq!(c.thread.menu.hot, Hot::Row(0), "Down lights Remove");
        c.page_key(36, 1000.0);
        assert!(sent(&mut c).is_empty() && sure(&c), "the first Return only asks");
        assert_eq!(on_page(&c), (Page::One, Some("claude")));
        c.page_key(36, 1500.0);
        assert_eq!(sent(&mut c), ["remove_model_claude"], "the second Return removes");
        assert_eq!(c.thread.menu.lists.page, Page::Models);

        // A click can also arm and a Return remove (and the other way round): one shared step.
        let mut c = page();
        c.menu_row(0, 1000.0);
        c.page_key(125, 1100.0);
        c.page_key(36, 1600.0);
        assert_eq!(sent(&mut c), ["remove_model_claude"]);
    }

    #[test]
    fn sure_ignores_a_double_click_and_goes_back_after_four_seconds_escape_or_another_click() {
        // A double click, by mouse or by Return, removes nothing; the second tap works at 0.4 s.
        for (name, tap) in [("click", 0), ("Return", 1)] {
            let go = |c: &mut Controller, at: f64| { if tap == 0 { c.menu_row(0, at) } else { c.page_key(36, at); } };
            let mut c = page();
            c.page_key(125, 10.0);
            go(&mut c, 1000.0);
            go(&mut c, 1100.0);
            assert!(sent(&mut c).is_empty() && sure(&c), "{name}: a second tap at 0.1 s does nothing");
            go(&mut c, 1399.0);
            assert!(sent(&mut c).is_empty() && sure(&c), "{name}: a tap at 0.399 s does nothing");
            go(&mut c, 1400.0);
            assert_eq!(sent(&mut c), ["remove_model_claude"], "{name}: a tap at 0.4 s removes");
        }

        // After 4 s it is "Remove" again, by the clock, and the wake is booked for that moment.
        let mut c = page();
        c.menu_row(0, 1000.0);
        assert_eq!(crate::native::next_wake(&c, 1000.0), Some(5000.0), "the redraw is booked for the end");
        c.hold_tick(4999.0, (0.0, 0.0), false);
        assert!(sure(&c), "still Sure? at 3.999 s");
        c.hold_tick(5000.0, (0.0, 0.0), false);
        assert!(!sure(&c) && sent(&mut c).is_empty(), "back to Remove at 4 s, nothing removed");
        only_asks(&mut c, 6000.0, "a click after the 4 s");
        // Even with no redraw in between, a late click asks again and does not remove.
        let mut c = page();
        c.menu_row(0, 1000.0);
        c.menu_row(0, 5000.0);
        assert!(sent(&mut c).is_empty() && sure(&c), "a click at 4 s after the first only asks again");
        assert_eq!(c.thread.menu.lists.one.armed, Some(5000.0), "and the 4 s start over");

        // Escape takes the question back and the page stays open; a second Escape steps back.
        let mut c = page();
        c.menu_row(0, 1000.0);
        c.key("cancel", 1100.0);
        assert!(!sure(&c) && sent(&mut c).is_empty(), "Escape turns it back, nothing removed");
        assert_eq!(on_page(&c), (Page::One, Some("claude")), "the page stays open on the first Escape");
        only_asks(&mut c, 2000.0, "a click after Escape");
        c.key("cancel", 2100.0);
        c.key("cancel", 2200.0);
        assert_eq!(c.thread.menu.lists.page, Page::Models, "the next Escape steps back a page");

        // A press anywhere else on the card turns it back; a press on Remove itself does not.
        for elsewhere in [None, Some(BACK_ROW), Some(7)] {
            let mut c = page();
            c.menu_row(0, 1000.0);
            c.press_elsewhere(elsewhere);
            assert!(!sure(&c) && sent(&mut c).is_empty(), "a press at {elsewhere:?} turns it back");
            only_asks(&mut c, 1600.0, "a click after a press elsewhere");
        }
        let mut c = page();
        c.menu_row(0, 1000.0);
        c.press_elsewhere(Some(0));
        assert!(sure(&c), "a press on Remove itself keeps Sure?");
        c.menu_row(0, 1500.0);
        assert_eq!(sent(&mut c), ["remove_model_claude"]);

        // The back arrow turns it back and leaves the page; it opens again as "Remove".
        let mut c = page();
        c.menu_row(0, 1000.0);
        c.menu_row(BACK_ROW, 1100.0);
        assert!(!sure(&c) && sent(&mut c).is_empty(), "the arrow removes nothing");
        assert_eq!(c.thread.menu.lists.page, Page::Models);
        c.right_click(Some(1));
        assert!(!sure(&c), "the page opens as Remove");
        only_asks(&mut c, 1600.0, "a click after the arrow and the page again");

        // The page is left in other ways: the menu shuts, the model leaves the list, the voice shuts every page.
        let mut c = page();
        c.menu_row(0, 1000.0);
        c.thread.menu.close();
        assert!(!sure(&c), "shutting the menu turns it back");
        c.menu_toggle();
        c.menu_row(2, 1200.0);
        c.right_click(Some(1));
        assert!(!sure(&c) && sent(&mut c).iter().all(|w| w != "remove_model_claude"), "reopened as Remove, nothing removed");
        only_asks(&mut c, 1800.0, "a click after the menu was shut and reopened");
        let mut c = page();
        c.menu_row(0, 1000.0);
        let gone = crate::native::model_strip::model_states::ModelChoice::from_value(&serde_json::json!({ "modelList": [{ "id": "instant", "name": "Instant", "group": "device", "state": "ready" }, { "id": "codex", "name": "Codex", "group": "tool", "state": "ready" }] }));
        c.thread.menu.lists.follow(gone);
        assert_eq!(c.thread.menu.lists.page, Page::Models);
        assert!(!sure(&c), "a page whose model is gone is not armed");
        assert!(sent(&mut c).is_empty());
    }
}
