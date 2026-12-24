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
