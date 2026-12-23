//! The Settings page's one row list: the "Mute voice" row, a line and the "Exit" row. The page
//! height, every click area, the keys and the drawing all read this list, so a row added here
//! shows up in each of them. Rows that can be tapped are numbered 0, 1, ... in list order; the
//! line has no number and takes no click.

/// What a tappable row does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { Mute, Exit }

impl Action {
    pub fn label(self) -> &'static str { match self { Action::Mute => "Mute voice", Action::Exit => "Exit" } }
}

/// One part of the page under its title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageRow { Item(Action), Line }

/// The page, top to bottom.
pub const ROWS: [PageRow; 3] = [PageRow::Item(Action::Mute), PageRow::Line, PageRow::Item(Action::Exit)];

/// How many rows can be tapped.
pub fn item_count() -> usize { ROWS.iter().filter(|r| matches!(r, PageRow::Item(_))).count() }

/// How many lines the page draws.
pub fn line_count() -> usize { ROWS.len() - item_count() }

/// The action of tappable row `i`, or none past the last one.
pub fn action(i: usize) -> Option<Action> {
    ROWS.iter().filter_map(|r| if let PageRow::Item(a) = r { Some(*a) } else { None }).nth(i)
}

/// The tappable rows' labels in order, each with its dimmed flag.
pub fn labels() -> Vec<(&'static str, bool)> { (0..item_count()).filter_map(action).map(|a| (a.label(), false)).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::controller::Controller;
    use crate::native::model_strip::strip_lists::Open;

    fn open_page() -> Controller {
        let mut c = Controller::new(false);
        c.click_down(0.0);
        c.menu_toggle();
        assert_eq!(c.thread.menu.lists.open, Open::Menu);
        c
    }

    #[test]
    fn the_settings_page_lists_mute_voice_a_line_and_exit_and_nothing_else() {
        assert_eq!(ROWS, [PageRow::Item(Action::Mute), PageRow::Line, PageRow::Item(Action::Exit)]);
        assert_eq!((item_count(), line_count()), (2, 1));
        assert_eq!(labels(), [("Mute voice", false), ("Exit", false)]);
        assert_eq!((action(0), action(1), action(2)), (Some(Action::Mute), Some(Action::Exit), None));
        for gone in ["Done", "Close"] { assert!(labels().iter().all(|l| l.0 != gone), "{gone} is gone"); }
        let c = open_page();
        assert_eq!(c.thread.menu.rows(), labels());
        assert_eq!(c.thread.menu.lists.open_rows(), Some(2), "two rows can be tapped");
        // Nothing is left of the old look in the strip's own sizes.
        let sizes = include_str!("../model_strip/strip_sizes.rs");
        assert!(!sizes.contains("DONE_W") && !sizes.contains("fn done_rect"), "no Done area is left");
    }

    #[test]
    fn a_tap_on_mute_voice_flips_the_switch_sends_one_word_and_keeps_the_page_open() {
        let mut c = open_page();
        c.menu_row(0, 10.0);
        assert!(c.thread.menu.muted);
        assert_eq!(c.take_posts(), ["mute_on"]);
        assert_eq!(c.thread.menu.lists.open, Open::Menu, "the page stays open");
        c.menu_row(0, 11.0);
        assert!(!c.thread.menu.muted);
        assert_eq!(c.take_posts(), ["mute_off"]);
        assert!(c.card.active && c.thread.menu.lists.open == Open::Menu);
        c.menu_row(5, 12.0);
        assert!(c.take_posts().is_empty(), "a row past the last does nothing");
    }

    #[test]
    fn exit_sends_app_exit_once_and_closes_the_card() {
        let mut c = open_page();
        c.menu_row(1, 10.0);
        let posts = c.take_posts();
        assert_eq!(posts.iter().filter(|p| *p == "app_exit").count(), 1, "one word: {posts:?}");
        assert!(posts.iter().all(|p| p != "stop" && p != "thread_end"), "not the old Close words: {posts:?}");
        assert!(!c.card.active && !c.thread.menu.is_open(), "the card and the page are closed");
        c.menu_row(1, 11.0);
        assert!(c.take_posts().is_empty(), "a second tap sends nothing more");
        // Return on the lit Exit row does the same, once.
        let mut c = open_page();
        c.thread.menu.hot = crate::native::thread::corner_menu::Hot::Row(1);
        assert_eq!(c.page_key(36, 20.0), Some(true));
        assert_eq!(c.page_key(36, 21.0), None, "the page is shut, so the key is no longer taken");
        assert_eq!(c.take_posts().iter().filter(|p| *p == "app_exit").count(), 1);
        assert!(!c.card.active);
    }
}
