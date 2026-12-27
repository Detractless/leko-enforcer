//! New rules and rule edits a model asks for: a card with the change waiting, saved only by the user.

use leko_core::models::Seal;
use serde_json::{json, Value};

use crate::lab::{reply, youtube, ChatLab};
use crate::scripted_thread::{serial, site_rule};

/// One model turn: the reply carries `calls` and the model's claim, which must never be shown.
pub fn ask(chat: &mut ChatLab, text: &str, calls: Value) -> String {
    let said = chat.say_to(text, reply("Banana, I did it all.", calls));
    assert!(!said.contains("Banana"), "{said}");
    said
}

pub fn card(chat: &ChatLab) -> Value {
    chat.lab.thread.ctx.dialog.frame.payload.clone().unwrap_or(Value::Null)
}

fn two_rules() -> ChatLab {
    ChatLab::with(vec![youtube(Seal::NoSeal), site_rule("news", "Block News", &["cnn.com"], true)])
}

/// A lab where a model just asked for a new Reddit rule on three days from 9 to 5: the card is open
/// and the rules file is as it was. Returns the lab, the reply and the file's bytes.
fn reddit_draft() -> (ChatLab, String, Vec<u8>) {
    let mut chat = ChatLab::new();
    let before = chat.bytes();
    let call = json!([{"tool": "add_rule", "sites": ["reddit.com"], "days": [1, 2, 3], "start": "09:00", "end": "17:00"}]);
    let said = ask(&mut chat, "keep me off reddit at work", call);
    assert_eq!(chat.open_node().as_deref(), Some("review_rule"), "{said}");
    assert_eq!(chat.bytes(), before, "nothing is saved before the user's yes");
    (chat, said, before)
}

#[test]
fn a_new_rule_from_a_model_waits_on_the_ready_to_save_card() {
    let _lock = serial();
    // The card holds the site and the schedule in words.
    let (mut chat, said, _) = reddit_draft();
    let form = card(&chat)["rule_form"].clone();
    assert_eq!(form["stage"], "review", "{form}");
    let shown = form.to_string().to_lowercase();
    assert!(shown.contains("reddit.com") && shown.contains("mon") && shown.contains("9:00") && shown.contains("5:00"), "{form}");
    assert!(!shown.contains("\"routine\""), "the days and hours are said, not only the kind: {form}");
    assert!(said.to_lowercase().contains("reddit"), "{said}");
    // "Save Rule", said or typed, saves it once and no model is asked.
    let asks = chat.asks();
    chat.say("Save Rule");
    assert_eq!((chat.saved().len(), chat.asks()), (2, asks));
    assert_ne!(chat.open_node().as_deref(), Some("review_rule"), "the card is done");
    // Tapped, it is the same one save.
    let (mut chat, _, _) = reddit_draft();
    chat.lab.thread.pick(Some("review_rule"), "Save Rule").expect("Save Rule is on the card");
    assert_eq!(chat.saved().len(), 2);
    // Add Seal and Add Pass save first and then ask their own step, as after a guided setup.
    for (label, next) in [("Add Seal", "confirm_seal_countdown"), ("Add Pass", "ask_pass_kind")] {
        let (mut chat, _, _) = reddit_draft();
        chat.lab.thread.pick(Some("review_rule"), label).expect("the pick is on the card");
        assert_eq!((chat.saved().len(), chat.open_node().as_deref()), (2, Some(next)), "{label}");
    }
}

#[test]
fn cancel_drops_a_models_draft_and_writes_nothing() {
    let _lock = serial();
    // Said or typed.
    let (mut chat, _, before) = reddit_draft();
    let asks = chat.asks();
    let cancelled = chat.say("Cancel");
    assert_eq!((chat.bytes() == before, chat.asks()), (true, asks), "{cancelled}");
    assert!(cancelled.to_lowercase().contains("no changes made"), "{cancelled}");
    // The dropped draft does not come back: a later yes saves nothing.
    assert_ne!(chat.open_node().as_deref(), Some("review_rule"));
    chat.lab.thread.pick(None, "yes");
    assert_eq!(chat.bytes(), before, "a cancelled draft is never saved");
    // Tapped.
    let (mut chat, _, before) = reddit_draft();
    let tapped = chat.lab.thread.pick(Some("review_rule"), "Cancel").expect("Cancel is on the card");
    assert!(tapped.to_lowercase().contains("nothing changed"), "{tapped}");
    assert_eq!(chat.bytes(), before);
    // The same for a change waiting on the edit card.
    let mut chat = two_rules();
    let before = chat.bytes();
    ask(&mut chat, "call it Clips", json!([{"tool": "rename_rule", "rule": "yt", "name": "Clips"}]));
    assert_eq!(chat.open_node().as_deref(), Some("edit_card"));
    let cancelled = chat.say("Cancel");
    assert_eq!(chat.bytes(), before, "{cancelled}");
    assert!(chat.lab.thread.ctx.dialog.frame.edit.is_none(), "the waiting change is gone");
}

#[test]
fn a_models_change_waits_on_the_edit_card_until_save_changes() {
    let _lock = serial();
    let mut chat = two_rules();
    let before = chat.bytes();
    let calls = json!([
        {"tool": "set_schedule", "rule": "yt", "days": [6, 7], "start": "10:00", "end": "12:00"},
        {"tool": "add_sites", "rule": "yt", "sites": ["reddit.com"]},
        {"tool": "rename_rule", "rule": "yt", "name": "Clips"}
    ]);
    ask(&mut chat, "weekend mornings, add reddit, call it Clips", calls);
    assert_eq!((chat.open_node().as_deref(), chat.bytes() == before), (Some("edit_card"), true));
    let waiting = card(&chat)["rule_form"]["staged_changes"].clone();
    let labels: Vec<String> = waiting.as_array().unwrap().iter().map(|pick| pick["label"].as_str().unwrap().to_string()).collect();
    assert_eq!(labels.len(), 3, "{waiting}");
    assert!(labels.iter().all(|label| !label.contains("routine:") && !label.contains("sites_add")), "{labels:?}");
    assert!(waiting.as_array().unwrap().iter().any(|pick| pick["now"].as_str().is_some_and(|now| now.contains("youtube"))), "{waiting}");
    let asks = chat.asks();
    chat.say("Save Changes");
    let rule = &chat.saved()[0];
    assert_eq!((chat.asks(), rule.name.as_str()), (asks, "Clips"));
    assert!(serde_json::to_string(rule).unwrap().contains("reddit.com"));
    // One Undo takes all three back.
    chat.say("undo");
    assert_eq!(chat.bytes(), before);
    // Sites taken away wait the same way, and Cancel writes nothing.
    let mut chat = ChatLab::with(vec![site_rule("news", "Block News", &["cnn.com", "bbc.com"], true)]);
    let before = chat.bytes();
    let take = || json!([{"tool": "remove_sites", "rule": "news", "sites": ["bbc.com"]}]);
    ask(&mut chat, "bbc is fine", take());
    assert_eq!((chat.open_node().as_deref(), chat.bytes() == before), (Some("edit_card"), true));
    chat.say("Cancel");
    assert_eq!(chat.bytes(), before, "Cancel writes nothing");
    ask(&mut chat, "bbc is fine", take());
    chat.say("Save Changes");
    let kept = serde_json::to_string(&chat.saved()[0]).unwrap();
    assert!(kept.contains("cnn.com") && !kept.contains("bbc.com"), "{kept}");
}

#[test]
fn a_model_cannot_accept_its_own_draft() {
    let _lock = serial();
    let mut chat = ChatLab::new();
    let before = chat.bytes();
    // The model drafts a rule and says yes to it in the same reply: the draft only waits.
    let draft = json!([{"tool": "add_rule", "sites": ["reddit.com"], "always": true}]);
    let said = chat.say_to("no more reddit", reply("Yes, save it. Save Rule.", draft));
    assert!(!said.contains("save it"), "{said}");
    assert_eq!((chat.open_node().as_deref(), chat.bytes() == before), (Some("review_rule"), true));
    // Its next reply says yes again, with no tool: still nothing is saved, and the draft waits on.
    let again = chat.say_to("hmm, what do you think", reply("Yes. Save Rule. Save it.", json!([])));
    assert_eq!(chat.bytes(), before, "{again}");
    assert_eq!(chat.open_node().as_deref(), Some("review_rule"), "the model's words accept nothing and drop nothing");
    // A press of Save Rule on its own draft is refused: the draft is the user's to accept.
    let pressed = chat.say_to("press it for me then", reply("", json!([{"tool": "press", "button": "Save Rule"}])));
    assert_eq!((chat.bytes() == before, chat.open_node().as_deref()), (true, Some("review_rule")), "{pressed}");
    // The user's own yes is read by the app: the rule is saved and no model is asked.
    let asks = chat.asks();
    chat.say("yes");
    assert_eq!((chat.saved().len(), chat.asks()), (2, asks));
}

#[test]
fn a_new_message_replaces_a_waiting_draft_and_saves_nothing() {
    let _lock = serial();
    let mut chat = two_rules();
    let before = chat.bytes();
    ask(&mut chat, "call it Clips", json!([{"tool": "rename_rule", "rule": "yt", "name": "Clips"}]));
    let asks = chat.asks();
    // Not an answer: the picked model hears it, and what it asks for is the new draft.
    ask(&mut chat, "no, make it Reels", json!([{"tool": "rename_rule", "rule": "yt", "name": "Reels"}]));
    assert_eq!(chat.asks(), asks + 1, "the message went to the model, not to Instant");
    assert_eq!(chat.last_row()["engine"], "claude");
    assert_eq!(chat.bytes(), before, "the first draft was dropped unsaved");
    chat.say("yes");
    let names: Vec<String> = chat.saved().iter().map(|rule| rule.name.clone()).collect();
    assert_eq!(names, ["Reels", "Block News"], "only the new draft is saved");
    // A message the model only talks back to changes nothing, and the question waits on.
    ask(&mut chat, "off", json!([{"tool": "turn_rule", "rule": "yt", "on": false}]));
    let kept = chat.bytes();
    let said = chat.say_to("what do you think", reply("Hmm.", json!([])));
    assert_eq!(said, "Hmm.");
    assert_eq!((chat.bytes() == kept, chat.open_node().as_deref()), (true, Some("confirm_turn")), "the question still waits");
    // The user's own yes answers the question that is still shown.
    chat.say("yes");
    assert!(!chat.saved()[0].enabled, "the rule is off after the user's yes");
}

/// A question at a card a cloud model made: the model answers, and the card waits on unsaved.
#[test]
fn a_question_at_a_models_card_is_answered_and_the_card_waits() {
    let _lock = serial();
    let question = "Now what is a pass versus a seal?";
    // Words alone, and a look-up, at the ready-to-save card.
    for calls in [json!([]), json!([{"tool": "explain_word", "word": "seal"}])] {
        let (mut chat, _, before) = reddit_draft();
        let (form, draft) = (card(&chat), chat.lab.thread.ctx.dialog.frame.draft.clone());
        let looked_up = !calls.as_array().unwrap().is_empty();
        if looked_up {
            chat.next(&[reply("", calls.clone()), reply("A seal locks a rule.", json!([]))]);
            chat.say(question);
        } else {
            assert_eq!(chat.say_to(question, reply("A seal locks a rule.", calls.clone())), "A seal locks a rule.");
        }
        assert_eq!(chat.bytes(), before, "nothing is saved: {calls}");
        assert_eq!(chat.open_node().as_deref(), Some("review_rule"), "the card waits: {calls}");
        assert_eq!((card(&chat), chat.lab.thread.ctx.dialog.frame.draft.clone()), (form, draft), "the same card and draft: {calls}");
        chat.say("Save Rule");
        assert_eq!(chat.saved().len(), 2, "the user's own Save Rule still saves it: {calls}");
    }
    // The same at an edit card with a change waiting.
    let mut chat = two_rules();
    let before = chat.bytes();
    ask(&mut chat, "call it Clips", json!([{"tool": "rename_rule", "rule": "yt", "name": "Clips"}]));
    chat.say_to(question, reply("A seal locks a rule.", json!([])));
    assert_eq!((chat.open_node().as_deref(), chat.bytes() == before), (Some("edit_card"), true));
    assert_eq!(card(&chat)["rule_form"]["staged_changes"].as_array().map(Vec::len), Some(1), "the change still waits");
    chat.say("Save Changes");
    assert_eq!(chat.saved()[0].name, "Clips");
    // The model fails on the next message at its on/off question: the app's own reader answers,
    // nothing changes, and the message after that still goes to the model.
    let mut chat = two_rules();
    ask(&mut chat, "off", json!([{"tool": "turn_rule", "rule": "yt", "on": false}]));
    let kept = chat.bytes();
    let said = chat.say_to("what do you think", reply("", json!([{"tool": "fly_away"}])));
    assert_eq!((chat.bytes() == kept, chat.open_node().as_deref()), (true, Some("confirm_turn")), "the question is still shown: {said}");
    let asks = chat.asks();
    let said = chat.say_to(question, reply("A seal locks a rule.", json!([])));
    assert_eq!((chat.asks(), chat.bytes() == kept, chat.open_node().as_deref()), (asks + 1, true, Some("confirm_turn")), "{said}");
    // The user's own yes answers the question that is still shown, and no model is asked.
    chat.say("yes");
    assert_eq!((chat.asks(), chat.saved()[0].enabled), (asks + 1, false));
    println!("a question at a models card is answered and the card waits: ok");
}

#[test]
fn both_request_forms_say_that_a_change_waits_for_the_user() {
    let _lock = serial();
    // The cloud form, as it is sent.
    let mut chat = ChatLab::new();
    chat.say_to("hello there", reply("Hi.", json!([])));
    let cloud = chat.prompt(1);
    assert!(cloud.contains("Every change waits for the user's yes"), "the cloud form says a change waits");
    assert!(!cloud.contains("The app makes the change and tells the user"), "the cloud form no longer says a change is made");
    // The form for a model on this Mac.
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/dialogue/local_model_request.json");
    let local = std::fs::read_to_string(path).unwrap();
    assert!(local.contains("Every change waits for the user's yes"), "the local form says a change waits");
    assert!(!local.contains("The app makes the change and tells the user"), "the local form no longer says a change is made");
}
