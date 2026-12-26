//! Questions a model's change opens, who answers them, and what a new message does to a draft.

use leko_core::models::Seal;
use serde_json::json;

use crate::draft_tests::ask;
use crate::lab::{countdown, youtube, ChatLab};
use crate::scripted_thread::{serial, site_rule};

fn two_rules() -> ChatLab {
    ChatLab::with(vec![youtube(Seal::NoSeal), site_rule("news", "Block News", &["cnn.com"], true)])
}

#[test]
fn turning_rules_on_or_off_waits_for_one_yes() {
    let _lock = serial();
    let mut chat = two_rules();
    let before = chat.bytes();
    let calls = json!([{"tool": "turn_rule", "rule": "yt", "on": false}, {"tool": "turn_rule", "rule": "news", "on": false}]);
    let said = ask(&mut chat, "off for both", calls);
    assert!(said.contains('?') && said.contains("Block YouTube") && said.contains("Block News"), "{said}");
    assert_eq!(chat.bytes(), before);
    let asks = chat.asks();
    chat.say("no");
    assert_eq!((chat.bytes() == before, chat.asks()), (true, asks));
    ask(&mut chat, "off for both", json!([{"tool": "turn_rule", "rule": "yt", "on": false}, {"tool": "turn_rule", "rule": "news", "on": false}]));
    let asks = chat.asks();
    chat.say("yes");
    assert_eq!((chat.saved().iter().all(|rule| !rule.enabled), chat.asks()), (true, asks));
    // One Undo takes both back.
    chat.say("undo");
    assert!(chat.saved().iter().all(|rule| rule.enabled));
    // One rule is asked about the same way: nothing changes before the yes.
    let mut chat = two_rules();
    let before = chat.bytes();
    let said = ask(&mut chat, "let me think about it", json!([{"tool": "turn_rule", "rule": "yt", "on": false}]));
    assert!(said.contains('?') && said.contains("Block YouTube") && !said.contains("Block News"), "{said}");
    assert_eq!(chat.bytes(), before, "the rule is still on");
    chat.say("yes");
    let on: Vec<bool> = chat.saved().iter().map(|rule| rule.enabled).collect();
    assert_eq!(on, [false, true]);
}

#[test]
fn a_seal_from_a_model_is_asked_first_and_a_delete_still_is() {
    let _lock = serial();
    let mut chat = ChatLab::new();
    let before = chat.bytes();
    let said = ask(&mut chat, "seal it", json!([{"tool": "seal_rule", "rule": "yt"}]));
    assert!(chat.open_node().is_some_and(|node| node.starts_with("confirm_seal")), "{said}");
    assert_eq!(chat.bytes(), before, "nothing is sealed before the yes");
    chat.say("no");
    assert_eq!((chat.bytes() == before, chat.saved()[0].seal == Seal::NoSeal), (true, true));
    // With the user's yes the seal is put on, and no model is asked.
    ask(&mut chat, "seal it", json!([{"tool": "seal_rule", "rule": "yt"}]));
    let asks = chat.asks();
    chat.say("yes");
    assert_eq!((chat.saved()[0].seal != Seal::NoSeal, chat.asks()), (true, asks));
    // A delete keeps its yes or no question.
    let mut chat = ChatLab::new();
    let before = chat.bytes();
    ask(&mut chat, "delete it", json!([{"tool": "delete_rule", "rule": "yt"}]));
    assert_eq!(chat.open_node().as_deref(), Some("confirm_delete"));
    assert_eq!(chat.bytes(), before, "nothing is deleted before the yes");
    chat.say("yes");
    assert!(chat.saved().is_empty());
}

#[test]
fn a_seal_refuses_a_draft_and_a_late_seal_refuses_the_save() {
    let _lock = serial();
    let shorter = || json!([{"tool": "set_schedule", "rule": "yt", "minutes": 1}]);
    // A change the seal does not allow: plain words, no draft, the same file.
    let mut chat = ChatLab::with(vec![youtube(countdown())]);
    let before = chat.bytes();
    let said = ask(&mut chat, "one minute is enough", shorter());
    assert!(said.to_lowercase().contains("seal"), "{said}");
    assert_eq!((chat.bytes() == before, chat.lab.thread.ctx.dialog.frame.edit.is_none()), (true, true));
    assert_ne!(chat.open_node().as_deref(), Some("edit_card"), "no card with a Save button is shown");
    // A seal that starts while the draft waits refuses the save.
    let mut chat = ChatLab::new();
    ask(&mut chat, "one minute is enough", shorter());
    assert_eq!(chat.open_node().as_deref(), Some("edit_card"), "without a seal the change waits");
    let mut sealed = chat.saved();
    sealed[0].seal = countdown();
    leko_core::store::atomic::save(&chat.lab.thread.rules, &leko_core::store::native_json::NativeStore { version: 1, rules: sealed }).unwrap();
    let sealed_bytes = chat.bytes();
    let refused = chat.say("Save Changes");
    assert_eq!(chat.bytes(), sealed_bytes, "{refused}");
}

#[test]
fn two_rules_in_one_reply_and_an_unreadable_file_each_say_what_happened() {
    let _lock = serial();
    let mut chat = two_rules();
    let before = chat.bytes();
    let calls = json!([{"tool": "rename_rule", "rule": "yt", "name": "Clips"}, {"tool": "rename_rule", "rule": "news", "name": "Reading"}]);
    let said = ask(&mut chat, "rename both", calls);
    assert!(said.contains("Block News") && said.to_lowercase().contains("left"), "{said}");
    assert_eq!((chat.open_node().as_deref(), chat.bytes() == before), (Some("edit_card"), true));
    chat.say("yes");
    let saved = chat.saved();
    assert_eq!((saved[0].name.as_str(), saved[1].name.as_str()), ("Clips", "Block News"), "the second rule is not changed behind the card");
    // A rules file that cannot be read: no draft, and the reply says so.
    let mut chat = ChatLab::new();
    std::fs::write(&chat.lab.thread.rules, "{ this is not a rules file").unwrap();
    let before = chat.bytes();
    let said = ask(&mut chat, "rename it", json!([{"tool": "rename_rule", "rule": "yt", "name": "Clips"}]));
    assert_eq!(said, "I couldn't read your rules file, so I left it unchanged.");
    assert_eq!((chat.bytes() == before, chat.open_node()), (true, None));
}
