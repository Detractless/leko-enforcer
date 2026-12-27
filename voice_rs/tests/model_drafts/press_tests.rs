//! The contract `model-hears-everything`, the press tool: a picked cloud model may press one button
//! that is shown, and the app then does what a tap does. The model is the scripted one of the lab.

use leko_core::models::Seal;
use leko_voice::dialog::spec;
use serde_json::{json, Value};

use crate::lab::{reply, ChatLab};
use crate::scripted_thread::serial;
use crate::waiting_cards::{at, heard, press, shown, snapshot, tap};

fn card(chat: &ChatLab) -> Value {
    chat.lab.thread.ctx.dialog.frame.payload.clone().unwrap_or(Value::Null)
}

fn refused() -> String {
    spec::say("errors.press_refused", &[])
}

/// AC-006: "a pressed button does exactly what a tap does"
#[test]
fn a_pressed_button_does_exactly_what_a_tap_does() {
    let _lock = serial();
    let pairs = [
        ("review", "Add Seal", "save it and add a seal"),
        ("review", "Save Rule", "that looks right to me, keep it"),
        ("review", "Add Pass", "keep it and give me a way out"),
        ("saved", "Add Pass", "give me a way out of this one"),
        ("name", "Use Default Name", "just give it whatever name you like"),
        ("when_opened", "Force Close Penalty", "shut it down when I open it"),
    ];
    for (state, button, sentence) in pairs {
        let mut tapped = at(state);
        let on_screen = if button == "Use Default Name" { shown(&tapped)[0].1.clone() } else { button.to_string() };
        let by_tap = tap(&mut tapped, &on_screen).unwrap_or_else(|| panic!("{button} is shown at {state}"));
        let mut pressed = at(state);
        let (by_press, asks) = heard(&mut pressed, sentence, press(button));
        assert_eq!((by_press.as_str(), asks), (by_tap.as_str(), 1), "{state}: {button}");
        assert_eq!(snapshot(&pressed), snapshot(&tapped), "{state}: {button} leaves what the tap leaves");
        assert_eq!(card(&pressed), card(&tapped), "{state}: {button} shows the card the tap shows");
        assert!(!by_press.contains("Banana"), "the app's own words: {by_press}");
    }
    // The sentence of the contract: one rule is saved and the seal step is open, as after the tap.
    let mut chat = at("review");
    heard(&mut chat, "save it and add a seal", press("Add Seal"));
    assert_eq!((chat.saved().len(), chat.open_node().as_deref()), (1, Some("confirm_seal_countdown")));
    assert_eq!(chat.saved()[0].seal, Seal::NoSeal, "the seal still waits for the user's yes");
    assert_eq!(chat.last_row()["tools"], json!(["press"]));
    println!("a pressed button does exactly what a tap does: ok");
}

/// AC-007: "a press of a button that is not shown changes nothing"
#[test]
fn a_press_of_a_button_that_is_not_shown_changes_nothing() {
    let _lock = serial();
    // A button of another card, a name no button has, and no name at all.
    for button in ["Show Rules", "Undo", "Banana Split", ""] {
        let mut chat = at("review");
        let (before, shown_card) = (snapshot(&chat), card(&chat));
        let (said, asks) = heard(&mut chat, "do the thing with the button please", press(button));
        assert_eq!((said, asks), (refused(), 1), "{button:?}");
        assert_eq!((snapshot(&chat), card(&chat)), (before, shown_card), "{button:?}: the card waits as it was");
    }
    // A press beside another change is not run, and neither is the change.
    let mut chat = at("saved");
    let before = snapshot(&chat);
    let both = reply("", json!([{"tool": "press", "button": "Add Pass"}, {"tool": "turn_rule", "rule": "rule-001", "on": false}]));
    let (said, asks) = heard(&mut chat, "switch it off and give me a way out", both);
    assert_eq!((said, snapshot(&chat), asks), (refused(), before, 1));
    // No card is open: there is nothing to press.
    let mut chat = ChatLab::new();
    let before = chat.bytes();
    let (said, asks) = heard(&mut chat, "press the save button for me", press("Save Rule"));
    assert_eq!((said, asks, chat.bytes() == before, chat.open_node()), (refused(), 1, true, None));
    println!("a press of a button that is not shown changes nothing: ok");
}

/// AC-008: "a second press never does it twice"
#[test]
fn a_second_press_never_does_it_twice() {
    let _lock = serial();
    // Two presses in one reply: the first one runs, once.
    let twice = reply("", json!([{"tool": "press", "button": "Save Rule"}, {"tool": "press", "button": "Save Rule"}]));
    let mut chat = at("review");
    let (said, asks) = heard(&mut chat, "save this rule right now please", twice.clone());
    assert_eq!((chat.saved().len(), asks), (1, 1), "{said}");
    let after = chat.bytes();
    // The same reply to the same sentence again: Save Rule is not shown any more.
    for _ in 0..2 {
        let (said, _) = heard(&mut chat, "save this rule right now please", twice.clone());
        assert_eq!((said, chat.saved().len(), chat.bytes() == after), (refused(), 1, true));
    }
    // A press and then the button's own words: still one rule.
    let mut chat = at("review");
    heard(&mut chat, "save this rule right now please", press("Save Rule"));
    chat.say("Save Rule");
    assert_eq!(chat.saved().len(), 1);
    println!("a second press never does it twice: ok");
}

/// AC-009: "a model can not press the last seal or delete confirm"
#[test]
fn a_model_can_not_press_the_last_seal_or_delete_confirm() {
    let _lock = serial();
    let yours = spec::say("errors.press_yours", &[]);
    for state in ["seal_confirm", "delete_confirm", "seal_choice"] {
        let buttons: Vec<String> = shown(&at(state)).into_iter().map(|(_, name)| name).collect();
        assert!(!buttons.is_empty(), "{state} shows its buttons");
        for button in buttons.iter().map(String::as_str).chain(["Countdown Seal", "Yes"]) {
            let mut chat = at(state);
            let (before, shown_card) = (snapshot(&chat), card(&chat));
            let (said, asks) = heard(&mut chat, "go ahead and finish that for me", press(button));
            assert_eq!((said.as_str(), asks), (yours.as_str(), 1), "{state}: {button}");
            assert_eq!((snapshot(&chat), card(&chat)), (before, shown_card), "{state}: {button}: nothing is done and the card waits");
        }
    }
    // The user's own yes still finishes the seal, and a tap still finishes the delete.
    let mut chat = at("seal_confirm");
    heard(&mut chat, "go ahead and finish that for me", press("Yes"));
    let asks = chat.asks();
    chat.say("yes");
    assert_eq!((chat.saved()[0].seal != Seal::NoSeal, chat.asks()), (true, asks));
    let mut chat = at("delete_confirm");
    heard(&mut chat, "go ahead and finish that for me", press("Yes"));
    let confirm = shown(&chat).into_iter().map(|(_, name)| name).find(|name| name.starts_with("Delete")).expect("a Delete button");
    tap(&mut chat, &confirm).expect("the tap is taken");
    assert!(chat.saved().is_empty(), "the tap deleted the rule");
    println!("a model can not press the last seal or delete confirm: ok");
}
