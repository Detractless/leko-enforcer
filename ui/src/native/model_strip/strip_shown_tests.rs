//! Which models the bar offers: an older settings file, the hidden models, the last shown model,
//! and a bar with no model ready. Plain state; the strip's drawing is checked at the end of two tests.

use super::strip_lists::{Model, ModelChoice, Open, Page, StripLists, ALL, BACK_ROW};
use crate::native::controller::Controller;
use serde_json::{json, Value};

fn entry(id: &str, group: &str, state: &str) -> Value {
    json!({"id": id, "name": format!("{}{}", id[..1].to_uppercase(), &id[1..]), "group": group, "state": state})
}

/// A written list: Instant and the three tools, in the given states, with `hidden` turned off.
fn written(chosen: &str, states: [&str; 4], hidden: &[&str]) -> ModelChoice {
    let [i, c, g, x] = states;
    ModelChoice::from_value(&json!({
        "chosenModel": chosen, "hiddenModels": hidden,
        "modelList": [entry("instant", "device", i), entry("claude", "tool", c), entry("gemini", "tool", g), entry("codex", "tool", x)],
    }))
}

fn labels(lists: &StripLists) -> Vec<&'static str> { lists.model_rows().iter().map(|r| r.label).collect() }

/// The strip drawn once over `lists`: (the icon hidden, the name hidden, the arrow hidden).
#[cfg(target_os = "macos")]
fn drawn(lists: &StripLists) -> (bool, bool, bool) {
    use super::strip_layers::StripLayers;
    use crate::native::palette::DARK;
    use crate::native::thread::corner_menu::CornerMenu;
    use objc2_quartz_core::CALayer;
    objc2::rc::autoreleasepool(|_| {
        let (mut strip, mut menu) = (StripLayers::new(&CALayer::new(), 2.0), CornerMenu::default());
        menu.lists = lists.clone();
        strip.render(&menu, &DARK, 50.0);
        (strip.icon.isHidden(), strip.name.isHidden(), strip.arrow.isHidden())
    })
}

/// AC-016: "an_older_settings_file_shows_every_model_and_keeps_the_pick"
#[test]
fn an_older_settings_file_shows_every_model_and_keeps_the_pick() {
    // No `modelList` and no `hiddenModels`: every model is shown and the rows come from `modelTools`.
    let old = ModelChoice::from_value(&json!({"chosenModel": "instant", "modelTools": ["claude"]}));
    assert!(old.list.is_none() && old.hidden.is_empty());
    assert_eq!(old.offered(), ALL.to_vec(), "every model is shown");
    assert!(!old.none_ready() && !old.lone());
    let entries: Vec<_> = old.entries().iter().map(|e| (e.id.clone(), e.state)).collect();
    use super::model_states::State::{Connect, Ready};
    assert_eq!(entries, [("instant".to_string(), Ready), ("claude".to_string(), Ready), ("gemini".to_string(), Connect), ("codex".to_string(), Connect)]);
    let mut lists = StripLists::default();
    lists.follow(old);
    assert_eq!((lists.shown(), labels(&lists)), (Model::Instant, vec!["Claude", "Gemini", "Codex"]), "the old dim rows stay");
    // The pick stays: Claude is chosen from the list and is still in use after the bar is drawn again.
    lists.toggle(Open::Models);
    assert_eq!(lists.pick(0), Some("model_claude"));
    assert_eq!(lists.shown(), Model::Claude);
    // The first written list wins over the pick, and takes over the rows.
    lists.follow(written("instant", ["ready", "ready", "connect", "missing"], &[]));
    assert_eq!(lists.shown(), Model::Instant);
    assert_eq!(labels(&lists), ["Claude"]);
}

/// AC-017: "the_bar_list_offers_only_ready_models_that_are_not_hidden"
#[test]
fn the_bar_list_offers_only_ready_models_that_are_not_hidden() {
    let mut lists = StripLists::default();
    lists.follow(written("instant", ["ready", "ready", "connect", "ready"], &[]));
    assert_eq!(labels(&lists), ["Claude", "Codex"], "Gemini needs a sign-in, so it is not offered");
    lists.follow(written("instant", ["ready", "ready", "connect", "ready"], &["codex"]));
    assert_eq!(labels(&lists), ["Claude"], "a hidden model leaves the list");
    lists.follow(written("claude", ["missing", "ready", "ready", "ready"], &["gemini"]));
    assert_eq!(labels(&lists), ["Codex"], "the shown model and the missing and hidden ones are not rows");
    assert!(lists.model_rows().iter().all(|r| !r.dim), "every offered row can be tapped");
}

/// AC-018: "the_last_shown_model_cannot_be_hidden_and_a_lone_model_has_no_list"
#[test]
fn the_last_shown_model_cannot_be_hidden_and_a_lone_model_has_no_list() {
    let mut lists = StripLists::default();
    lists.follow(written("instant", ["ready", "ready", "missing", "missing"], &[]));
    assert!(!lists.choice().lone());
    assert_eq!(lists.tap_entry(1).as_deref(), Some("hide_model_claude"));
    assert!(lists.choice().lone(), "one shown model is left");
    assert_eq!(lists.tap_entry(0), None, "the last shown model cannot be turned off");
    assert!(lists.choice().hidden == ["claude"], "and nothing was hidden by that tap");
    lists.toggle(Open::Models);
    assert_eq!(lists.open, Open::Folded, "a lone model opens no list");
    #[cfg(target_os = "macos")]
    assert!(drawn(&lists).2, "and its strip has no arrow");
    assert_eq!(lists.tap_entry(1).as_deref(), Some("show_model_claude"), "a hidden model is turned on again");
    lists.toggle(Open::Models);
    assert_eq!(lists.open, Open::Models, "two shown models give the list back");
    #[cfg(target_os = "macos")]
    assert!(!drawn(&lists).2, "and the arrow");
}

/// AC-023: "with_no_model_ready_the_strip_shows_the_download_icon_and_opens_the_models_page"
#[test]
fn with_no_model_ready_the_strip_shows_the_download_icon_and_opens_the_models_page() {
    let none = written("instant", ["missing", "connect", "connect", "connect"], &[]);
    assert!(none.none_ready());
    let mut lists = StripLists::default();
    lists.follow(none.clone());
    #[cfg(target_os = "macos")]
    assert_eq!(drawn(&lists), (true, true, false), "the download icon takes the place of the icon and the name");
    // A tap on the strip opens the Models page, and its back arrow leads to Settings.
    let open = || {
        let mut c = Controller::new(false);
        c.click_down(0.0);
        c.thread.menu.lists.follow(none.clone());
        c
    };
    let mut c = open();
    c.model_toggle();
    assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Menu, Page::Models));
    assert_eq!(c.take_posts(), ["check_models"]);
    c.menu_row(BACK_ROW, 1.0);
    assert_eq!((c.thread.menu.lists.open, c.thread.menu.lists.page), (Open::Menu, Page::Settings));
    // Return on a typed message sends nothing and opens the page; a ready model sends as usual.
    let mut c = open();
    assert!(c.send_needs_models());
    assert_eq!((c.thread.menu.lists.page, c.take_posts()), (Page::Models, vec!["check_models".to_string()]));
    let mut ready = open();
    ready.thread.menu.lists.follow(written("instant", ["ready", "missing", "missing", "missing"], &[]));
    assert!(!ready.send_needs_models() && ready.thread.menu.lists.open == Open::Folded);
    // The `models_needed` event opens the page and is never an error state.
    let mut c = open();
    c.handle_message(&json!({"type": "models_needed"}), 2.0);
    assert_eq!((c.thread.menu.lists.page, c.visual_state() != "error"), (Page::Models, true));
    assert!(c.card.active, "the column stays");
}

/// A written list with the tool first, then Instant, then the added models given as (id, name, state).
fn with_added(chosen: &str, added: &[(&str, &str, &str)], hidden: &[&str]) -> ModelChoice {
    let mut list = vec![entry("claude", "tool", "ready"), entry("instant", "device", "ready")];
    list.extend(added.iter().map(|(id, name, state)| json!({"id": id, "name": name, "group": "device", "state": state})));
    list.push(entry("gemini", "tool", "connect"));
    ModelChoice::from_value(&json!({"chosenModel": chosen, "hiddenModels": hidden, "modelList": list}))
}

fn open_with(choice: ModelChoice) -> Controller {
    let mut c = Controller::new(false);
    c.click_down(0.0);
    c.thread.menu.lists.follow(choice);
    c
}

/// AC-001: "the_bar_list_is_built_from_the_model_list_and_offers_added_models_by_name"
#[test]
fn the_bar_list_is_built_from_the_model_list_and_offers_added_models_by_name() {
    let mut lists = StripLists::default();
    lists.follow(with_added("instant", &[("qwen-4", "Qwen 4", "ready"), ("tiny-2", "Tiny 2", "missing")], &[]));
    assert_eq!(labels(&lists), ["Qwen 4", "Claude"], "on-device first, then tools; a model that is not ready is not offered");
    assert_eq!(lists.model_rows().iter().map(|r| r.word).collect::<Vec<_>>(), ["model_qwen-4", "model_claude"]);
    // An added model says "Local on disk" like Instant does, and the tool says "Cloud via CLI": one set of words.
    assert_eq!(lists.model_rows().iter().map(|r| r.hint.as_str()).collect::<Vec<_>>(), ["Local on disk", "Cloud via CLI"]);
    lists.follow(with_added("qwen-4", &[("qwen-4", "Qwen 4", "ready")], &[]));
    assert_eq!(lists.model_rows().iter().map(|r| (r.label, r.hint.as_str())).collect::<Vec<_>>(), [("Instant", "Local on disk"), ("Claude", "Cloud via CLI")]);
    lists.follow(with_added("instant", &[("qwen-4", "Qwen 4", "ready"), ("tiny-2", "Tiny 2", "ready")], &["tiny-2"]));
    assert_eq!(labels(&lists), ["Qwen 4", "Claude"], "a hidden added model is not offered");
    // The added model in use is the shown one and leaves the rows; Instant takes its place in them.
    lists.follow(with_added("qwen-4", &[("qwen-4", "Qwen 4", "ready")], &[]));
    assert_eq!((lists.shown_name(), labels(&lists)), ("Qwen 4", vec!["Instant", "Claude"]));
    // A pick that is gone falls back to the first built-in model that is ready.
    lists.follow(with_added("qwen-4", &[("qwen-4", "Qwen 4", "missing")], &[]));
    assert_eq!((lists.shown_name(), labels(&lists)), ("Instant", vec!["Claude"]));
    // With Instant missing, the added model alone is shown, with no list.
    lists.follow(ModelChoice::from_value(&json!({"chosenModel": "instant", "modelList": [entry("instant", "device", "missing"), json!({"id": "qwen-4", "name": "Qwen 4", "group": "device", "state": "ready"})]})));
    assert_eq!(lists.shown_name(), "Qwen 4");
    assert!(lists.choice().lone() && !lists.choice().none_ready());
}

/// AC-002: "an_added_model_shows_the_cube_icon_and_a_long_name_ends_in_dots"
#[test]
fn an_added_model_shows_the_cube_icon_and_a_long_name_ends_in_dots() {
    use super::strip_lists::Icon;
    let long = "Qwen Coder Large Instruct 7B";
    let mut lists = StripLists::default();
    lists.follow(with_added("instant", &[("qwen-4", "Qwen 4", "ready"), ("big", long, "ready")], &[]));
    let rows = lists.model_rows();
    assert_eq!((rows[0].icon, rows[1].icon), (Some(Icon::Cube), Some(Icon::Cube)));
    assert_eq!(rows[0].label, "Qwen 4", "a short name is shown whole");
    assert!(rows[1].label.ends_with("...") && rows[1].label.chars().count() <= 14 && long.starts_with(rows[1].label.trim_end_matches("...")), "{:?}", rows[1].label);
    lists.follow(with_added("big", &[("big", long, "ready")], &[]));
    assert_eq!(lists.shown_icon(), Icon::Cube);
    assert!(lists.shown_name().ends_with("...") && lists.shown_name().chars().count() <= 14);
    let b = super::strip_sizes::button_rect(lists.shown_name());
    assert!(b.0 + b.2 <= super::strip_sizes::BAR_W / 2.0, "the long name keeps the button in the left half");
    assert_eq!(super::strip_lists::Model::Claude.icon(), Icon::Claude, "the built-in icons stay");
    #[cfg(target_os = "macos")]
    assert_eq!(super::models_icons::icon_art::tint(Icon::Cube), None, "the cube takes the bar's gray ink");
    #[cfg(target_os = "macos")]
    {
        use crate::native::{model_strip::strip_sizes::ICON_W, icon_paths::path_data::bounds};
        let (_, _, w, h) = bounds(crate::native::pill_layers::as_path(&super::models_icons::icon_art::outline(Icon::Cube)));
        assert!((w.max(h) - ICON_W).abs() < 0.01, "the cube fills its box: {w} by {h}");
    }
}

/// AC-003: "a_tap_on_an_added_model_sends_its_word_once_and_the_strip_shows_it"
#[test]
fn a_tap_on_an_added_model_sends_its_word_once_and_the_strip_shows_it() {
    let mut c = open_with(with_added("instant", &[("qwen-4", "Qwen 4", "ready")], &[]));
    c.model_toggle();
    c.menu_row(0, 10.0);
    assert_eq!(c.take_posts(), ["model_qwen-4"], "exactly one word");
    assert_eq!((c.thread.menu.lists.shown_name(), c.thread.menu.lists.shown_icon()), ("Qwen 4", super::strip_lists::Icon::Cube));
    assert_eq!(c.thread.menu.lists.open_rows(), None, "the list folds");
    c.menu_row(0, 11.0);
    assert!(c.take_posts().is_empty(), "a quick second tap sends nothing more");
    // The settings read later win; once the voice wrote the pick the strip keeps showing it.
    c.thread.menu.lists.follow(with_added("qwen-4", &[("qwen-4", "Qwen 4", "ready")], &[]));
    assert_eq!(c.thread.menu.lists.shown_name(), "Qwen 4");
    c.thread.menu.lists.follow(with_added("instant", &[("qwen-4", "Qwen 4", "ready")], &[]));
    assert_eq!(c.thread.menu.lists.shown_name(), "Instant", "the strip follows the file when the voice refused");
    // A built-in model is still sent as before, and takes the strip back from an added one.
    c.model_toggle();
    c.menu_row(0, 12.0);
    c.take_posts();
    c.model_toggle();
    c.menu_row(1, 13.0);
    assert_eq!(c.take_posts(), ["model_claude"]);
    assert_eq!(c.thread.menu.lists.shown(), Model::Claude);
    assert_eq!(c.thread.menu.lists.shown_name(), "Claude");
}

/// AC-004: "the_bar_list_scrolls_past_eight_rows_and_four_built_in_models_look_as_before"
#[test]
fn the_bar_list_scrolls_past_eight_rows_and_four_built_in_models_look_as_before() {
    use crate::native::model_strip::strip_sizes::{list_extra, DIVIDER_H, LIST_PAD, ROW_H, STRIP_H};
    use crate::native::settings_pages::page_rows::PageRow;
    use crate::native::settings_pages::page_sizes::MAX_ROWS;
    let names: Vec<(String, String)> = (1..=10).map(|i| (format!("m{i}"), format!("Model {i}"))).collect();
    let added: Vec<(&str, &str, &str)> = names.iter().map(|(i, n)| (i.as_str(), n.as_str(), "ready")).collect();
    let mut c = open_with(with_added("instant", &added, &[]));
    c.model_toggle();
    let lists = &c.thread.menu.lists;
    assert_eq!((lists.model_rows().len(), lists.open_rows()), (11, Some(MAX_ROWS)), "ten added models and Claude: 8 rows are shown");
    assert_eq!(list_extra(MAX_ROWS), 8.0 * ROW_H + 9.0, "a list of 8 rows with no line");
    assert_eq!(lists.list_extra(), 8.0 * ROW_H + 9.0 + 9.0, "8 rows and the 9 pt line band, however far it is scrolled");
    assert_eq!((lists.max_scroll(), lists.list_offset()), (3.0 * ROW_H, 0));
    assert_eq!(lists.list_places().1, None, "the line is under the 8 rows shown: out of view");
    c.thread.menu.lists.scroll_by(2.0 * ROW_H);
    c.thread.menu.lists.scroll_by(10_000.0);
    assert_eq!(c.thread.menu.lists.list_offset(), 3, "the list stops at its end");
    // At the end the line has moved up with the rows, and the last row ends inside the list: not cut off.
    let end = &c.thread.menu.lists;
    let (ys, line) = end.list_places();
    let view_end = STRIP_H + LIST_PAD + end.list_extra() - 2.0 * LIST_PAD - DIVIDER_H;
    assert_eq!((ys.len(), line.is_some()), (8, true));
    assert!(ys[7] + ROW_H <= view_end && line.is_some_and(|y| y < ys[7]), "the last row is whole: {ys:?} in {view_end}");
    assert_eq!(end.list_parts().iter().filter(|p| **p == PageRow::Line).count(), 1, "never more than one line");
    c.thread.menu.lists.scroll_by(-ROW_H);
    assert_eq!(c.thread.menu.lists.list_offset(), 2);
    c.menu_row(0, 10.0);
    assert_eq!(c.take_posts(), ["model_m3"], "row 0 of the scrolled list is the third row");
    // Eight rows and fewer do not scroll.
    let few: Vec<(&str, &str, &str)> = added[..7].to_vec();
    let c = open_with(with_added("instant", &few, &[]));
    let mut lists = c.thread.menu.lists.clone();
    lists.toggle(Open::Models);
    assert_eq!((lists.model_rows().len(), lists.max_scroll(), lists.scroll_by(5.0)), (8, 0.0, false));
    // Four built-in models give the same rows in the same order as before.
    for (chosen, want) in [("instant", vec!["Claude", "Gemini", "Codex"]), ("claude", vec!["Instant", "Gemini", "Codex"]), ("codex", vec!["Instant", "Claude", "Gemini"])] {
        let mut l = StripLists::default();
        l.follow(written(chosen, ["ready", "ready", "ready", "ready"], &[]));
        l.toggle(Open::Models);
        assert_eq!((labels(&l), l.open_rows(), l.max_scroll()), (want, Some(3), 0.0), "{chosen}");
        // Tools only look as before; Instant over two tools adds the one 9 pt line.
        let (line, band) = if chosen == "instant" { (false, 0.0) } else { (true, 9.0) };
        assert_eq!((l.list_parts().contains(&PageRow::Line), l.list_extra()), (line, list_extra(3) + band), "{chosen}");
        assert_eq!(l.shown_name(), l.shown().name());
    }
}
