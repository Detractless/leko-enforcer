//! The older tests of one model's page state: the bar's right-click, the icon, following the model by
//! its id, "Remove" and its keys, and the last ready model.

use super::super::fixtures::{entry, mixed, models_page};
use super::*;
use crate::native::model_strip::model_states::{Entry, ModelChoice};
use crate::native::model_strip::strip_sizes::ROWS_X;
use super::super::side_facts;
use crate::native::settings_pages::page_rows::PageRow;
use serde_json::json;

fn choice(entries: &[(&str, &str, &str)], hidden: &[&str]) -> ModelChoice {
    let list: Vec<_> = entries.iter().map(|(id, group, st)| entry(id, id, group, st)).collect();
    ModelChoice::from_value(&json!({ "modelList": list, "hiddenModels": hidden }))
}

#[test]
fn a_right_click_on_the_bar_opens_nothing_and_on_a_row_of_the_bars_list_opens_that_models_page() {
    // The bar with every list shut: nothing opens, on a row number or off it.
    let mut c = models_page(mixed());
    c.thread.menu.close();
    (c.right_click(None), c.right_click(Some(0)));
    assert_eq!(c.thread.menu.lists.open, Open::Folded, "only the hold opens Settings");
    // The Settings page: a right-click on its rows or beside them changes nothing.
    c.menu_toggle();
    (c.right_click(Some(1)), c.right_click(None));
    assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Menu, Page::Settings));
    c.thread.menu.close();
    // The bar's own list (Instant is in use, so it holds Claude and Codex): the row's model opens.
    c.model_toggle();
    assert_eq!(c.thread.menu.lists.open, Open::Models);
    c.thread.menu.hot = Hot::Row(0);
    c.right_click(None);
    assert_eq!(c.thread.menu.lists.open, Open::Models, "beside the rows the list stays as it is");
    c.right_click(Some(1));
    let lists = &c.thread.menu.lists;
    assert_eq!((lists.open, lists.page, lists.one.id.as_deref()), (Open::Menu, Page::One, Some("codex")));
    assert_eq!((lists.title(), lists.title_icon(), c.thread.menu.hot), ("Codex".to_string(), Some(Icon::Codex), Hot::None));
    assert_eq!(lists.shown().name(), "Instant", "the model in use is not changed");
    // Back leads to the Models page, then to Settings.
    assert!(c.thread.menu.lists.back());
    assert_eq!(c.thread.menu.lists.page, Page::Models);
    assert!(c.take_posts().iter().all(|w| w == "check_models"), "no model word is sent");
}

#[test]
fn the_models_icon_stands_in_front_of_its_name_only_on_its_own_page() {
    let mut c = models_page(mixed());
    assert_eq!((c.thread.menu.lists.title_icon(), c.thread.menu.lists.title_icon_w()), (None, 0.0), "the Models page has none");
    c.right_click(Some(0));
    let lists = &c.thread.menu.lists;
    assert_eq!((lists.title_icon(), lists.title_icon_w()), (Some(Icon::Bolt), ICON_W + ICON_GAP), "Instant's own icon");
    // The back area reaches past the arrow, the icon and the name.
    let name_w = crate::native::model_strip::strip_sizes::name_width("Instant");
    assert_eq!(lists.back_area().2, title_x() + ICON_W + ICON_GAP + name_w + BACK_PAD - ROWS_X);
    for (row, icon) in [(1, Icon::Claude), (2, Icon::Gemini), (3, Icon::Codex)] {
        let mut c = models_page(mixed());
        c.right_click(Some(row));
        assert_eq!(c.thread.menu.lists.title_icon(), Some(icon));
    }
}

#[test]
fn the_page_follows_its_model_by_id_and_steps_back_when_the_model_is_gone() {
    let mut c = models_page(mixed());
    c.right_click(Some(1));
    // The list is written again with Claude first and not ready: the page stays on Claude.
    c.thread.menu.lists.follow(choice(&[("claude", "tool", "connect"), ("instant", "device", "ready"), ("codex", "tool", "ready")], &[]));
    let lists = &c.thread.menu.lists;
    assert_eq!((lists.page, lists.title()), (Page::One, "claude".to_string()));
    assert_eq!(lists.one_entry().map(|e| e.state), Some(crate::native::model_strip::model_states::State::Connect), "with its new state");
    c.menu_row(0, 100.0);
    c.menu_row(0, 600.0);
    assert_eq!(c.take_posts(), ["remove_model_claude"], "Remove still belongs to Claude after the rows were renumbered");
    // The page steps back to Models when its model leaves the list.
    let mut c = models_page(mixed());
    c.right_click(Some(1));
    c.thread.menu.lists.follow(choice(&[("instant", "device", "ready"), ("codex", "tool", "ready")], &[]));
    assert_eq!(c.thread.menu.lists.page, Page::Models);
    assert_eq!(c.thread.menu.lists.one, OneModel::default());
    // An unreadable file does the same, from the model's page, and the Models page shows what it shows today.
    let mut c = models_page(mixed());
    c.right_click(Some(2));
    let mut bad = mixed();
    bad.unreadable = true;
    c.thread.menu.lists.follow(bad);
    assert_eq!(c.thread.menu.lists.page, Page::Models);
    assert_eq!(c.thread.menu.lists.page_items(), 1, "one note row: the file cannot be read");
    // The Models list is where it was left: a scrolled list steps back to the same place.
    let nine: Vec<(String, &str, &str)> = (0..10).map(|i| (format!("tool-{i}"), "tool", "ready")).collect();
    let refs: Vec<(&str, &str, &str)> = nine.iter().map(|(a, b, d)| (a.as_str(), *b, *d)).collect();
    let mut c = models_page(choice(&refs, &[]));
    assert!(c.thread.menu.lists.scroll_by(32.0));
    c.right_click(Some(8));
    assert_eq!(c.thread.menu.lists.one.id.as_deref(), Some("tool-8"));
    c.thread.menu.lists.follow(choice(&refs[..5], &[]));
    assert_eq!((c.thread.menu.lists.page, c.thread.menu.lists.scroll), (Page::Models, 0.0), "the scroll place is held to what the shorter list allows");
}

#[test]
fn remove_sends_one_word_for_the_pages_model_and_steps_back_to_models() {
    let mut c = models_page(mixed());
    c.thread.menu.hot = Hot::Row(0);
    c.right_click(Some(3));
    c.menu_row(0, 1000.0);
    assert!(c.take_posts().is_empty() && c.thread.menu.lists.is_sure(), "the first click only asks");
    c.menu_row(0, 1500.0);
    assert_eq!(c.take_posts(), ["remove_model_codex"], "the word carries the page's model, not the lit row's");
    let lists = &c.thread.menu.lists;
    assert_eq!((lists.open, lists.page), (Open::Menu, Page::Models));
    // A second click, as a double click would, lands on the Models list and sends nothing.
    c.menu_row(1, 1600.0);
    assert!(c.take_posts().is_empty(), "a second click sends nothing");
    assert_eq!(c.thread.menu.lists.page, Page::Models);
    // Later the Models list takes clicks again.
    c.menu_row(1, 2000.0);
    assert_eq!(c.take_posts(), ["hide_model_claude"]);
    // Return on the lit row does the same, once.
    let mut c = models_page(mixed());
    c.right_click(Some(2));
    c.page_key(125, 10.0);
    assert_eq!(c.thread.menu.hot, Hot::Row(0));
    c.page_key(36, 12.0);
    assert!(c.take_posts().is_empty(), "Return only asks");
    c.page_key(36, 700.0);
    c.page_key(36, 701.0);
    assert_eq!(c.take_posts(), ["remove_model_gemini"]);
}

#[test]
fn sure_waits_for_a_second_click_and_turns_back_by_time_escape_the_arrow_or_another_click() {
    let page = || { let mut c = models_page(mixed()); c.right_click(Some(1)); c };
    // A double click removes nothing; a click after 0.4 s removes.
    let mut c = page();
    c.menu_row(0, 1000.0);
    c.menu_row(0, 1100.0);
    assert!(c.take_posts().is_empty() && c.thread.menu.lists.is_sure(), "a click inside 0.4 s does nothing");
    c.menu_row(0, 1400.0);
    assert_eq!(c.take_posts(), ["remove_model_claude"]);
    // After 4 s it is "Remove" again, and the wake is booked for that moment.
    let mut c = page();
    c.menu_row(0, 1000.0);
    assert_eq!(crate::native::next_wake(&c, 1000.0), Some(5000.0));
    c.hold_tick(4999.0, (0.0, 0.0), false);
    assert!(c.thread.menu.lists.is_sure());
    c.hold_tick(5000.0, (0.0, 0.0), false);
    assert!(!c.thread.menu.lists.is_sure());
    c.menu_row(0, 6000.0);
    assert!(c.take_posts().is_empty() && c.thread.menu.lists.is_sure(), "a late click asks again");
    // Escape takes the question back and the page stays; the second Escape steps back.
    c.key("cancel", 6100.0);
    assert!(!c.thread.menu.lists.is_sure() && c.thread.menu.lists.page == Page::One);
    c.key("cancel", 6200.0);
    assert_eq!(c.thread.menu.lists.page, Page::Models);
    // The back arrow, a click elsewhere and leaving the page all turn it back; nothing is removed.
    let mut c = page();
    c.menu_row(0, 1000.0);
    c.press_elsewhere(None);
    assert!(!c.thread.menu.lists.is_sure());
    c.menu_row(0, 2000.0);
    c.press_elsewhere(Some(0));
    assert!(c.thread.menu.lists.is_sure(), "a press on Remove itself keeps it");
    c.menu_row(crate::native::model_strip::strip_lists::BACK_ROW, 2100.0);
    assert!(!c.thread.menu.lists.is_sure());
    c.right_click(Some(1));
    assert!(!c.thread.menu.lists.is_sure(), "the page opens as Remove");
    c.menu_row(0, 3000.0);
    c.thread.menu.close();
    c.thread.menu.lists.show_models_page();
    c.right_click(Some(1));
    assert!(!c.thread.menu.lists.is_sure() && c.take_posts().iter().all(|w| w == "check_models"));
    // A dimmed Remove never asks.
    let mut c = models_page(choice(&[("instant", "device", "ready"), ("claude", "tool", "ready")], &["instant"]));
    c.right_click(Some(1));
    c.menu_row(0, 100.0);
    assert!(!c.thread.menu.lists.is_sure());
}

#[test]
fn the_last_ready_model_shows_remove_dimmed_and_a_click_sends_nothing() {
    let only = || choice(&[("instant", "device", "ready"), ("claude", "tool", "ready"), ("gemini", "tool", "connect")], &["instant"]);
    let mut c = models_page(only());
    c.right_click(Some(1));
    assert!(c.thread.menu.lists.remove_dimmed(), "Claude is the last model that is ready and shown");
    c.menu_row(0, 100.0);
    assert!(c.take_posts().is_empty(), "a click sends nothing");
    assert_eq!((c.thread.menu.lists.page, c.thread.menu.lists.one.id.as_deref()), (Page::One, Some("claude")), "the page stays open");
    c.thread.menu.hot = Hot::Row(0);
    c.page_key(36, 101.0);
    assert!(c.take_posts().is_empty(), "Return sends nothing either");
    // A model that is not ready can always be removed.
    let mut c = models_page(only());
    c.right_click(Some(2));
    assert!(!c.thread.menu.lists.remove_dimmed());
    c.menu_row(0, 100.0);
    c.menu_row(0, 600.0);
    assert_eq!(c.take_posts(), ["remove_model_gemini"]);
    // Instant has no Remove on its page at all.
    let mut c = models_page(only());
    c.right_click(Some(0));
    assert!(c.thread.menu.lists.page_rows().iter().all(|r| !matches!(r, PageRow::Button(_))));
    // With two ready and shown models neither is the last.
    let mut c = models_page(choice(&[("instant", "device", "ready"), ("claude", "tool", "ready")], &[]));
    c.right_click(Some(1));
    assert!(!c.thread.menu.lists.remove_dimmed());
    // The settings change while the page is open: Instant is hidden and Claude becomes the last.
    c.thread.menu.lists.follow(choice(&[("instant", "device", "ready"), ("claude", "tool", "ready")], &["instant"]));
    assert!(c.thread.menu.lists.remove_dimmed());
}

fn instant_page(row: serde_json::Value) -> crate::native::controller::Controller {
    let mut c = models_page(ModelChoice::from_value(&json!({ "modelList": [row, entry("claude", "Claude", "tool", "ready")] })));
    assert!(c.thread.menu.lists.open_one(0));
    c
}

fn kinds(c: &crate::native::controller::Controller) -> Vec<PageRow> {
    c.thread.menu.lists.page_rows().into_iter().filter(|r| matches!(r, PageRow::Facts(_) | PageRow::Quiet(_) | PageRow::Text(_))).collect()
}

#[test]
fn instant_shows_state_and_size_as_cells_and_never_comes_with() {
    let c = instant_page(json!({ "id": "instant", "name": "Instant", "group": "device", "state": "ready", "bytes": 494_078_530u64 }));
    let facts = c.thread.menu.lists.fact_list();
    assert_eq!(facts, [("State".to_string(), "Ready".to_string()), ("Size".to_string(), "494 MB".to_string())]);
    assert!(facts.iter().all(|f| f.0 != "Comes with" && f.1 != "Leko"), "no Comes with Leko: {facts:?}");
    assert_eq!(kinds(&c), [PageRow::Facts(0)], "one row of cells and no old list row");
    let places = side_facts::spread(side_facts::run_len(&facts, 0), 400.0);
    assert_eq!(places, [(0.0, 200.0), (200.0, 200.0)], "side by side, value above label");
}

#[test]
fn instant_with_no_size_shows_one_state_cell_and_no_size_cell() {
    let no_size = |row: serde_json::Value| instant_page(row).thread.menu.lists.fact_list();
    let ready = |extra: serde_json::Value| { let mut r = entry("instant", "Instant", "device", "ready"); r.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone()); r };
    let state = [("State".to_string(), "Ready".to_string())];
    assert_eq!(no_size(ready(json!({}))), state, "an older voice program sends no size");
    assert_eq!(no_size(ready(json!({ "bytes": 0 }))), state, "0 is no size, never 0 MB");
    let gone = no_size(json!({ "id": "instant", "name": "Instant", "group": "device", "state": "missing", "bytes": 120_000_000u64 }));
    assert_eq!(gone, [("State".to_string(), "Not downloaded".to_string())], "files not on this Mac: one cell");
    let c = instant_page(ready(json!({})));
    assert_eq!(kinds(&c), [PageRow::Facts(0)]);
    assert!(c.thread.menu.lists.fact_list().iter().all(|f| !f.1.trim().is_empty() && !f.1.starts_with("0 ")), "no empty or zero cell");
}

#[test]
fn cloud_and_hugging_face_pages_and_every_button_are_unchanged() {
    use super::super::fixtures::{buttons, hub_row, one_page};
    let pair = |l: &str, v: &str| (l.to_string(), v.to_string());
    // A cloud page: State and Messages go to share one row; Remove only.
    let mut c = models_page(mixed());
    assert!(c.thread.menu.lists.open_one(1));
    assert_eq!(c.thread.menu.lists.fact_list(), [pair("State", "Ready"), pair("Messages go to", "Anthropic")]);
    assert_eq!((kinds(&c), buttons(&c)), (vec![PageRow::Facts(0)], vec![Action::Remove]));
    // An added Hugging Face model (its file not there): State and Size, the link and Remove.
    let c = one_page(hub_row("Qwen/Qwen3-4B-GGUF", "/m/q.gguf"));
    assert_eq!(c.thread.menu.lists.fact_list(), [pair("State", "Ready"), pair("Size", "2.5 GB")]);
    assert_eq!((kinds(&c), buttons(&c)), (vec![PageRow::Facts(0)], vec![Action::CopyLink, Action::Remove]));
    let rows = c.thread.menu.lists.page_rows();
    assert!(crate::native::settings_pages::page_sizes::pills_w(&rows) <= crate::native::model_strip::strip_sizes::BAR_W);
    // Instant has no Remove.
    let c = instant_page(json!({ "id": "instant", "name": "Instant", "group": "device", "state": "ready", "bytes": 5_000_000u64 }));
    assert!(buttons(&c).is_empty(), "Instant still has no Remove");
    // A model found in Browse: its date, license and test as cells, with the page and Add.
    let mut c = models_page(mixed());
    let about = crate::native::model_strip::model_states::About { repo: "a/B-GGUF".into(), maker: "A".into(), bytes: 5_000_000, since: "2025-05-05".into(), license: "mit".into(), tested: true, ..Default::default() };
    c.thread.menu.lists.open_candidate(Candidate { entry: Entry { id: "a/B-GGUF".into(), name: "B".into(), device: true, state: crate::native::model_strip::model_states::State::Missing, via: crate::native::model_strip::model_states::Via::Nothing, about }, words: "{}".into(), block: 0 });
    let labels: Vec<_> = c.thread.menu.lists.fact_list().into_iter().map(|f| f.0).collect();
    assert_eq!(labels, ["Made by", "Size", "Upload date", "License", "Leko"]);
    assert_eq!((buttons(&c), kinds(&c).len()), (vec![Action::OpenPage, Action::Add], 2), "the maker line, then one row of four cells");
}
