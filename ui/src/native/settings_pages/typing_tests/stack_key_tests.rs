//! The older key tests of the open Settings pages, kept beside `page_stack.rs` so that file stays small.

use super::tests::{models_page, open_page};
use crate::native::controller::Controller;
use crate::native::model_strip::strip_lists::{Open, Page, BACK_ROW};
use crate::native::thread::corner_menu::Hot;

#[test]
fn the_right_arrow_opens_the_model_page_and_the_keys_reach_remove() {
    let (mut c, _) = models_page();
    let (page, lit) = (|c: &Controller| c.thread.menu.lists.page, |c: &Controller| c.thread.menu.hot);
    assert_eq!((c.page_key(124, 1.0), page(&c)), (Some(true), Page::Models), "Right with no row lit opens nothing");
    for (code, t) in [(125, 2.0), (125, 3.0), (124, 4.0)] { c.page_key(code, t); }
    assert_eq!((page(&c), lit(&c)), (Page::One, Hot::None), "Right on the lit row opens that model's page");
    c.page_key(125, 5.0);
    assert_eq!(lit(&c), Hot::Row(0), "Down lights Remove, the only row");
    c.page_key(123, 9.0);
    assert_eq!(page(&c), Page::Models, "Left steps back from the model's page");
    c.right_click(Some(1));
    c.page_key(125, 10.0);
    c.page_key(49, 11.0);
    assert_eq!((c.take_posts().last().cloned(), page(&c)), (None, Page::One), "Space on Remove only asks");
    c.page_key(49, 611.0);
    assert_eq!((c.take_posts().last().cloned(), page(&c)), (Some("remove_model_claude".to_string()), Page::Models), "Space again acts on Remove");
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
    assert_eq!(lit(&c), Hot::Row(0), "Down lights Voice first");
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
    assert_eq!(c.thread.menu.lists.page_items(), 4, "the back arrow is no row: Up from Voice lands on Exit, never on the arrow");
    c.page_key(126, 5.5);
    assert!(lit(&c) == Hot::Row(3) && lit(&c) != Hot::Row(BACK_ROW));
    c.page_key(125, 5.7);
    // Return and Space act on the lit row; the page stays open on Voice.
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
