//! The contract `model-hears-everything`, part A: while the app waits on a question or a card, a
//! sentence goes to the picked cloud model, and words alone change nothing. The model is the
//! scripted one of the lab; no real model is asked.

use leko_voice::dialog::spec;
use leko_voice::harness::model_reply::{read, read_on_this_mac};
use leko_voice::model_choice::add_model::{use_helper, Helper};
use leko_voice::model_choice::local_runner::use_llama;
use serde_json::{json, Value};

use crate::lab::{reply, ChatLab, CLAUDE_FAILED};
use crate::scripted_thread::serial;
use crate::waiting_cards::{add, at, at_with, heard, press, shown, snapshot, tap, words, ANSWER, QUESTION, STATES};

const TOO_LONG: &str = "Claude took too long, so Instant answered.";

fn card(chat: &ChatLab) -> Value {
    chat.lab.thread.ctx.dialog.frame.payload.clone().unwrap_or(Value::Null)
}

/// AC-001: "a question on the review card is answered and nothing is saved"
#[test]
fn a_question_on_the_review_card_is_answered_and_nothing_is_saved() {
    let _lock = serial();
    let mut chat = at("review");
    let (before, shown_card) = (snapshot(&chat), card(&chat));
    assert!(shown_card.is_object(), "the ready-to-save card is shown");
    let (said, asks) = heard(&mut chat, QUESTION, words());
    assert_eq!((said.as_str(), asks), (ANSWER, 1), "the model's own answer");
    assert!(chat.saved().is_empty(), "nothing is saved");
    assert_eq!(chat.lab.thread.ctx.dialog.frame.pending_question, None, "no seal step opened");
    assert_eq!((snapshot(&chat), card(&chat)), (before, shown_card), "the same card waits");
    // The card still takes its own buttons after the answer.
    tap(&mut chat, "Save Rule").expect("Save Rule is still shown");
    assert_eq!(chat.saved().len(), 1);
    println!("a question on the review card is answered and nothing is saved: ok");
}

/// AC-002: "every waiting state sends a sentence to the model and keeps waiting"
#[test]
fn every_waiting_state_sends_a_sentence_to_the_model_and_keeps_waiting() {
    let _lock = serial();
    for (state, _) in STATES {
        let mut chat = at(state);
        let before = snapshot(&chat);
        let (said, asks) = heard(&mut chat, QUESTION, words());
        assert_eq!(asks, 1, "{state}: one ask");
        assert!(said.starts_with(ANSWER), "{state}: {said}");
        assert_eq!(snapshot(&chat), before, "{state}: the rule so far, the saved rules and what waits are unchanged");
        assert_eq!(chat.last_row()["outcome"], "conversation_or_help", "{state}");
    }
    println!("every waiting state sends a sentence to the model and keeps waiting: ok");
}

/// AC-003: "button words and a plain yes no or cancel never reach the model"
#[test]
fn button_words_and_a_plain_yes_no_or_cancel_never_reach_the_model() {
    let _lock = serial();
    let mut checked = 0;
    for (state, _) in STATES {
        let first = at(state);
        let node = first.open_node().unwrap();
        let mut texts: Vec<String> = shown(&first).into_iter().map(|(_, name)| name).collect();
        let options = spec::node(&node).map(|node| node.options).unwrap_or_default();
        texts.extend(options.iter().filter_map(|option| option.hears.first().cloned()));
        texts.extend(["yes", "no", "cancel", "undo", "", "Yes.", "No!"].map(String::from));
        for text in texts {
            let mut cloud = at(state);
            let asks = cloud.asks();
            let said = cloud.say(&text);
            assert_eq!(cloud.asks(), asks, "{state}: {text:?} is read by the app");
            // The app acts on it as it does with no cloud model picked. A line with several
            // wordings takes turns, so what it did is compared and not its words.
            let mut own = at_with(state, "instant");
            assert_eq!((said.is_empty(), snapshot(&cloud)), (own.say(&text).is_empty(), snapshot(&own)), "{state}: {text:?}");
            checked += 1;
        }
    }
    assert!(checked >= 11 * 8, "{checked} answers were checked");
    println!("button words and a plain yes no or cancel never reach the model: ok");
}

/// AC-004: "the request names the waiting question and its buttons and no path or app id"
#[test]
fn the_request_names_the_waiting_question_and_its_buttons_and_no_path_or_app_id() {
    let _lock = serial();
    for (state, told) in STATES {
        let mut chat = at(state);
        let node = chat.open_node().unwrap();
        heard(&mut chat, QUESTION, words());
        let (request, prompt) = (chat.request(chat.asks()), chat.prompt(chat.asks()));
        let question = &request["question"];
        assert_eq!(question["id"], told, "{state}");
        let buttons: Vec<&str> = question["buttons"].as_array().expect("a list of buttons").iter().filter_map(Value::as_str).collect();
        // The names are the form's own, never filled in with a site or an app.
        let written: Vec<String> = spec::node(&node).unwrap().options.into_iter().map(|option| option.label).collect();
        if state == "seal_choice" {
            assert!(buttons.len() >= 2 && buttons.iter().all(|name| name.contains("Seal")), "{state}: {buttons:?}");
        } else {
            assert_eq!(buttons, written, "{state}");
            assert!(!buttons.is_empty(), "{state}");
        }
        assert_eq!(question.as_object().unwrap().len(), 2, "{state}: an id and the buttons, nothing more");
        // The rule so far goes along only while a rule is being made.
        let making = ["kind", "pick", "schedule", "when_opened", "name", "review"].contains(&state);
        assert_eq!(request.get("open_rule").is_some(), making, "{state}");
        let support = chat.lab.support.display().to_string();
        for private in ["com.example", ".app\"", ".app/", "/Applications", "/var/", "/Users/", support.as_str(), "youtube.com/"] {
            assert!(!prompt.contains(private), "{state}: the request holds {private:?}");
        }
    }
    println!("the request names the waiting question and its buttons and no path or app id: ok");
}

/// AC-005: "a you choose answer at the name question gives the default name"
#[test]
fn a_you_choose_answer_at_the_name_question_gives_the_default_name() {
    let _lock = serial();
    let mut tapped = at("name");
    let label = shown(&tapped)[0].1.clone();
    tap(&mut tapped, &label).expect("Use Default Name is shown");
    assert_eq!(tapped.open_node().as_deref(), Some("review_rule"));
    for text in ["you pick", "whatever sounds good to you"] {
        let mut chat = at("name");
        let (said, asks) = heard(&mut chat, text, add(json!({"default_name": true})));
        assert_eq!(asks, 1, "{text}: {said}");
        assert_eq!(snapshot(&chat), snapshot(&tapped), "{text}: the rule gets the default name, as after the button");
        assert!(!format!("{:?}", chat.lab.thread.ctx.dialog.frame.draft).contains(text), "{text} is not the name");
        // The press of the button gives the same.
        let mut pressed = at("name");
        heard(&mut pressed, text, press("Use Default Name"));
        assert_eq!(snapshot(&pressed), snapshot(&tapped), "{text}");
        // Words alone name nothing: the name question waits.
        let mut talked = at("name");
        let before = snapshot(&talked);
        heard(&mut talked, text, words());
        assert_eq!(snapshot(&talked), before, "{text}");
    }
    println!("a you choose answer at the name question gives the default name: ok");
}

/// AC-010: "a slow or failed model on a card falls back and a question saves nothing"
#[test]
fn a_slow_or_failed_model_on_a_card_falls_back_and_a_question_saves_nothing() {
    let _lock = serial();
    for state in ["name", "review", "saved"] {
        // What the app's own reader says to the question, with no model picked.
        let mut own = at_with(state, "instant");
        // The rule so far and the saved rules of a snapshot, without what waits and its buttons.
        let held = |snapshot: &str| snapshot.lines().filter(|line| !["open ", "waits ", "buttons "].iter().any(|start| line.starts_with(start))).collect::<Vec<_>>().join("\n");
        let asked_at = snapshot(&own);
        let fixed = own.say(QUESTION);
        // The same card waits, or the one "Continue rule setup" button brings the question back.
        let before = snapshot(&own);
        assert_eq!(held(&before), held(&asked_at), "{state}: the app's own reader saves nothing: {fixed}");
        if before != asked_at {
            assert_eq!(own.open_node().as_deref(), Some("resume_setup"), "{state}: {fixed}");
            let buttons = shown(&own);
            assert_eq!(buttons.len(), 1, "{state}: {buttons:?}");
            tap(&mut own, &buttons[0].1).expect("the continue button is offered");
            assert_eq!(snapshot(&own), asked_at, "{state}: continue brings the same question back");
        }
        // Nothing comes back.
        let mut failed = at(state);
        assert_eq!(failed.say(QUESTION), format!("{CLAUDE_FAILED} {fixed}"), "{state}");
        assert_eq!(snapshot(&failed), before, "{state}: failed");
        // A reply that cannot be used: a tool that is not agreed, and a rule that is not there.
        for bad in [reply("", json!([{"tool": "fly_away"}])), reply("", json!([{"tool": "delete_rule", "rule": "rule-777"}]))] {
            let mut unusable = at(state);
            assert_eq!(unusable.say_to(QUESTION, bad.clone()), format!("{CLAUDE_FAILED} {fixed}"), "{state}: {bad}");
            assert_eq!(snapshot(&unusable), before, "{state}: {bad}");
        }
        // Past the time limit.
        let mut slow = at(state);
        slow.lab.toml("enabled = false\nlive_timeout_ms = 700");
        slow.slow(slow.asks() + 1);
        slow.next(&[press("Save Rule")]);
        assert_eq!(slow.say(QUESTION), format!("{TOO_LONG} {fixed}"), "{state}");
        assert_eq!(snapshot(&slow), before, "{state}: slow");
    }
    println!("a slow or failed model on a card falls back and a question saves nothing: ok");
}

/// AC-011: "the turn log holds the wait of each ask in milliseconds"
#[test]
fn the_turn_log_holds_the_wait_of_each_ask_in_milliseconds() {
    let _lock = serial();
    let waits = |chat: &ChatLab| -> Vec<u64> {
        let row = chat.last_row();
        let list = row["ask_ms"].as_array().unwrap_or_else(|| panic!("ask_ms in {row}"));
        list.iter().map(|wait| wait.as_u64().unwrap_or_else(|| panic!("a whole number, not {wait}"))).collect()
    };
    // One ask: words alone, and a press.
    let mut chat = at("review");
    heard(&mut chat, QUESTION, words());
    assert_eq!(waits(&chat).len(), 1);
    heard(&mut chat, "that looks right to me, keep it", press("Save Rule"));
    assert_eq!((waits(&chat).len(), chat.saved().len()), (1, 1));
    // Two asks: a look-up and the answer made from it.
    let mut chat = at("review");
    let asks = chat.asks();
    chat.next(&[reply("", json!([{"tool": "explain_word", "word": "seal"}])), words()]);
    chat.say(QUESTION);
    assert_eq!((chat.asks() - asks, waits(&chat).len()), (2, 2));
    // An ask that got nothing back was still waited on, and a slow one shows its wait.
    let mut failed = at("review");
    failed.say(QUESTION);
    assert_eq!(waits(&failed).len(), 1);
    let mut slow = at("review");
    slow.lab.toml("enabled = false\nlive_timeout_ms = 700");
    slow.slow(slow.asks() + 1);
    slow.say(QUESTION);
    assert!(waits(&slow)[0] >= 600, "the wait of the slow ask: {:?}", waits(&slow));
    // A turn the app read itself asked nobody.
    let mut own = at("review");
    own.say("Save Rule");
    assert!(own.last_row().get("ask_ms").is_none_or(|list| list.as_array().is_some_and(Vec::is_empty)));
    println!("the turn log holds the wait of each ask in milliseconds: ok");
}

/// Puts the helper and the runner back when a test ends.
struct Helping;
impl Drop for Helping {
    fn drop(&mut self) {
        use_helper(None);
        use_llama(None);
    }
}

/// AC-012: "an on device model and instant are asked exactly as before"
#[test]
fn an_on_device_model_and_instant_are_asked_exactly_as_before() {
    let _lock = serial();
    // Instant asks no model at any waiting state.
    for (state, _) in STATES {
        let mut chat = at_with(state, "instant");
        let asks = chat.asks();
        chat.say(QUESTION);
        assert_eq!(chat.asks(), asks, "{state}: Instant asks no model");
    }
    // A model on this Mac: what it is sent never holds the waiting question, the rule so far, the
    // app list or the press tool, and while a rule is being made the app reads the sentence.
    let _helping = Helping;
    for (state, _) in STATES {
        let mut chat = at(state);
        let list = json!({"version": 1, "models": [{"id": "own-fake", "name": "My model", "kind": "file", "path": "/x/mine.gguf"}]});
        std::fs::write(chat.lab.support.join("added-models.json"), list.to_string()).unwrap();
        use_helper(Some(Helper { exe: chat.lab.fake.clone(), extra: Vec::new() }));
        use_llama(Some(false));
        chat.choose("own-fake");
        let asks = chat.asks();
        chat.say(QUESTION);
        let making = ["kind", "pick", "schedule", "when_opened", "name", "review"].contains(&state);
        assert!(!(making && chat.asks() > asks), "{state}: the app reads a sentence at a rule being made");
        for ask in asks + 1..=chat.asks() {
            let prompt = chat.prompt(ask);
            for cloud_only in ["\"question\"", "open_rule", "\"press\"", "Zebra", "default_name"] {
                assert!(!prompt.contains(cloud_only), "{state}: its request holds {cloud_only:?}");
            }
        }
    }
    let pressed = r#"{"tools":[{"tool":"press","button":"Save Rule"}]}"#;
    assert!(read(pressed).is_ok() && read_on_this_mac(pressed, false).is_err(), "press is a cloud model's tool only");
    println!("an on device model and instant are asked exactly as before: ok");
}
