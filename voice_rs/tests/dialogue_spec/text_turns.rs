//! Tapped options and typed text: one shared text turn, stale picks, and the footer that every
//! reply card carries.

use std::any::Any;
use std::sync::Arc;

use leko_voice::bluetooth_output::device_lookup::{DeviceLookup, Snapshot};
use leko_voice::bluetooth_output::wake_tone::ToneOutput;
use leko_voice::bluetooth_output::warm_window::Timing;
use leko_voice::bluetooth_output::{Switches, Warmer};
use leko_voice::conversation::pill_actions::show_muted_reply;
use leko_voice::conversation::{footer_of, Conversation};
use leko_voice::ui_bridge::event_reply_card;
use serde_json::{json, Value};

use crate::scripted_thread::{serial, Thread};

struct NoDevices;
impl DeviceLookup for NoDevices {
    fn snapshot(&self) -> Snapshot {
        Snapshot::default()
    }
}

struct NoTone;
impl ToneOutput for NoTone {
    fn open(&self) -> Result<Box<dyn Any>, String> {
        Err("no tone in this test".to_string())
    }
}

fn quiet_warmer() -> Warmer {
    Warmer::new(Arc::new(NoDevices), Arc::new(NoTone), Switches { mic: false, warm: false }, Timing::LIVE)
}

fn at_kind_question() -> Thread {
    let mut thread = Thread::open();
    thread.say("Do I have any rules?");
    thread.say("Yes");
    thread
}

fn last_turn(thread: &Thread) -> (String, String) {
    let turn = thread.ctx.dialog.history.turns().last().expect("a turn").clone();
    (turn.user, turn.maeve)
}

/// AC-013: "a picked option gives the same reply as saying it"
#[test]
fn a_picked_option_gives_the_same_reply_as_saying_it() {
    let _lock = serial();
    let (mut spoken, mut tapped) = (at_kind_question(), at_kind_question());
    let by_voice = spoken.say("Websites");
    let by_tap = tapped.pick(Some("ask_target_kind"), "Websites").expect("the node is open");
    assert_eq!(by_voice, by_tap);
    assert_eq!(tapped.open_node(), spoken.open_node());
    assert_eq!(tapped.open_node().as_deref(), Some("ask_website_kind"));
    // History gets a plain user turn: the label as tapped, Maeve's reply beside it.
    assert_eq!(last_turn(&tapped), ("Websites".to_string(), by_tap));
    assert_eq!(last_turn(&spoken).0, "Websites");

    // Typed text takes the same road and lands in history as typed.
    let (mut said, mut typed) = (at_kind_question(), at_kind_question());
    for thread in [&mut said, &mut typed] {
        thread.say("websites");
        thread.say("specific websites");
    }
    let by_voice = said.say("Reddit");
    let by_type = typed.pick(None, "Reddit").expect("typed text has no node");
    assert_eq!(by_voice, by_type);
    assert_eq!(last_turn(&typed), ("Reddit".to_string(), by_type));
    assert_eq!(typed.open_node().as_deref(), Some("ask_schedule"));
    println!("a picked option gives the same reply as saying it: ok");
}

/// AC-014: "a pick for a question that is no longer open changes nothing"
#[test]
fn a_pick_for_a_question_that_is_no_longer_open_changes_nothing() {
    let _lock = serial();
    let mut thread = at_kind_question();
    let turns = thread.ctx.dialog.history.len();
    let open = thread.open_node();
    let calls = thread.router.calls.load(std::sync::atomic::Ordering::SeqCst);
    assert_eq!(thread.pick(Some("pick_site"), "Reddit"), None, "pick_site is not the open question");
    assert_eq!(thread.pick(Some("ask_schedule"), "1 hour"), None);
    assert_eq!(thread.ctx.dialog.history.len(), turns, "no history entry");
    assert_eq!(thread.open_node(), open, "the open question is unchanged");
    assert_eq!(thread.router.calls.load(std::sync::atomic::Ordering::SeqCst), calls, "no turn ran");
    assert!(thread.saved().is_empty());

    // The user spoke first: the old question is gone, so its tap does nothing.
    let mut spoke = at_kind_question();
    spoke.say("websites");
    assert_eq!(spoke.pick(Some("ask_target_kind"), "Apps"), None);
    assert_eq!(spoke.open_node().as_deref(), Some("ask_website_kind"));

    // A thread with nothing open ignores a node pick, too.
    let mut closed = Thread::open();
    assert_eq!(closed.pick(Some("ask_target_kind"), "Websites"), None);
    assert!(closed.ctx.dialog.history.is_empty());
    println!("a pick for a question that is no longer open changes nothing: ok");
}

fn footer_ids(footer: &Value) -> Vec<(String, String, String)> {
    footer["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| (o["id"].as_str().unwrap().into(), o["label"].as_str().unwrap().into(), o["mode"].as_str().unwrap().into()))
        .collect()
}

/// Finishes a turn the way the pill does, so the next card carries the thread's footer.
fn complete(conv: &mut Conversation, turn: u64, thread: &mut Thread) {
    let tag = conv.begin_turn(turn);
    assert!(conv.complete(tag, std::mem::take(&mut thread.ctx)));
}

/// AC-015: "every reply card carries the open question's options"
#[test]
fn every_reply_card_carries_the_open_questions_options() {
    let _lock = serial();
    let mut conv = Conversation::new(false);
    let mut thread = Thread::open();
    thread.say("Do I have any rules?");
    complete(&mut conv, 1, &mut thread);
    let card = event_reply_card("You have no rules yet. Want me to make one?");
    assert_eq!(card["type"], "reply_card");
    assert_eq!(card["footer"]["node"], "offer_first_rule");
    let yes_no = [("yes", "Yes", "select"), ("no", "No", "select")];
    let expected: Vec<(String, String, String)> = yes_no.iter().map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())).collect();
    assert_eq!(footer_ids(&card["footer"]), expected);

    // The next question swaps the options.
    let mut thread = at_kind_question();
    thread.ctx.apps = leko_voice::dialog::setup::AppCatalog::default();
    let footer = footer_of(&thread.ctx);
    assert_eq!(footer["node"], "ask_target_kind");
    let kinds = footer_ids(&footer);
    assert_eq!(kinds.iter().map(|k| k.1.as_str()).collect::<Vec<_>>(), ["Apps", "Websites", "Whole Device"]);
    assert!(kinds.iter().all(|k| k.2 == "select" && !k.0.is_empty()));
    complete(&mut conv, 2, &mut thread);
    assert_eq!(event_reply_card("What target should I use?")["footer"]["node"], "ask_target_kind");

    // A muted reply is a reply card too, with the same footer.
    let mut cards: Vec<Value> = Vec::new();
    show_muted_reply("What target should I use?", &mut |event| cards.push(event), &quiet_warmer());
    let muted = cards.iter().find(|c| c["type"] == "reply_card").expect("a reply card");
    assert_eq!(muted["footer"]["node"], "ask_target_kind");
    assert_eq!(footer_ids(&muted["footer"]), kinds);

    // No open question: an empty list, and a reset empties it again.
    let mut quiet = Thread::open();
    quiet.say("Hello");
    complete(&mut conv, 3, &mut quiet);
    assert_eq!(event_reply_card("Hi.")["footer"], json!({ "node": null, "options": [] }));
    conv.reset();
    assert_eq!(event_reply_card("Done.")["footer"]["options"], json!([]));
    println!("every reply card carries the open question's options: ok");
}
