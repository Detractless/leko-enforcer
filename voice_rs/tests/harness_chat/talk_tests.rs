//! The memory of the talk, and the messages that never start the tool.

use leko_core::models::Seal;
use serde_json::{json, Value};

use crate::lab::{reply, youtube, ChatLab};
use crate::scripted_thread::{serial, Thread};

fn talk(chat: &ChatLab, ask: usize) -> Vec<(String, String)> {
    let text = |line: &Value, key: &str| line[key].as_str().unwrap().to_string();
    chat.request(ask)["talk"].as_array().unwrap().iter().map(|line| (text(line, "from"), text(line, "text"))).collect()
}

fn pair(who: &str, text: &str) -> (String, String) {
    (who.to_string(), text.to_string())
}

#[test]
fn the_talk_is_remembered_and_forgotten_after_15_minutes() {
    let _lock = serial();
    let mut chat = ChatLab::new();
    chat.say_to("the red one", reply("Answer one.", json!([])));
    assert!(talk(&chat, 1).is_empty(), "a new start has no talk");
    chat.say_to("the blue part", reply("Answer two.", json!([])));
    assert_eq!(talk(&chat, 2)[1], pair("assistant", "Answer one."));
    assert_eq!((talk(&chat, 2).len(), talk(&chat, 2)[0].0.as_str()), (2, "user"));
    chat.say_to("the green part", reply("Answer three.", json!([])));
    chat.say_to("the black part", reply("Answer four.", json!([])));
    chat.say_to("the white part", reply("Answer five.", json!([])));
    let sent = talk(&chat, 5);
    assert_eq!((sent.len(), &sent[0], &sent[5]), (6, &pair("user", "the blue part"), &pair("assistant", "Answer four.")), "the last 6 messages");
    // What the app itself said about a change is part of the talk; the model's claim is not.
    let off = json!([{"tool": "turn_rule", "rule": "yt", "on": false}]);
    let said = chat.say_to("give me my videos back", reply("Banana.", off));
    chat.clock.advance(14 * 60);
    chat.say_to("and now", reply("Answer seven.", json!([])));
    assert_eq!(talk(&chat, 7).last(), Some(&pair("assistant", &said)), "14 quiet minutes keep the talk");
    // A turn Instant answers is kept too, and sends nothing.
    chat.choose("instant");
    let by_instant = chat.say("Do I have any rules?");
    assert_eq!(chat.asks(), 7, "nothing is sent while Instant is picked");
    chat.choose("claude");
    chat.lab.thread.ctx.dialog.frame.expire();
    chat.say_to("the pink part", reply("Answer eight.", json!([])));
    assert_eq!(talk(&chat, 8)[4..], [pair("user", "Do I have any rules?"), pair("assistant", &by_instant)]);
    chat.clock.advance(15 * 60);
    chat.say_to("turn that one off", reply("Which rule do you mean?", json!([])));
    assert!(talk(&chat, 9).is_empty(), "15 quiet minutes forget the talk");
}

#[test]
fn the_cloud_request_says_how_to_answer_a_hello() {
    let _lock = serial();
    let mut chat = ChatLab::new();
    chat.say_to("the red one", reply("Hello.", json!([])));
    let prompt = chat.prompt(1);
    assert!(prompt.contains("Answer a hello or a thanks in one short friendly sentence"), "{prompt}");
}

#[test]
fn both_request_forms_offer_the_full_usage_list() {
    let _lock = serial();
    let mut chat = ChatLab::new();
    chat.say_to("the red one", reply("Hello.", json!([])));
    let prompt = chat.prompt(1);
    assert!(prompt.contains(r#""of":"mac" or "all" for every app and site"#), "{prompt}");
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/dialogue/local_model_request.json");
    let local: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let tools = local["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 14, "show is the one new tool");
    let usage = tools.iter().find(|tool| tool["function"]["name"] == "see_usage").expect("the usage look-up");
    let of = usage["function"]["parameters"]["properties"]["of"]["description"].as_str().unwrap();
    assert!(of.contains("the word all"), "{of}");
}

#[test]
fn an_open_question_or_an_offered_button_never_starts_the_tool() {
    let _lock = serial();
    let mut chat = ChatLab::with(vec![youtube(Seal::NoSeal)]);
    let add = |site: &str| reply("", json!([{"tool": "add_rule", "sites": [site], "always": true}]));
    // Every button offered under a new rule, by its words, stays with Instant.
    for (i, words) in ["Add Seal", "seal it", "Add Pass", "add a pass", "Undo", "Show Rules"].into_iter().enumerate() {
        chat.lab.thread.ctx.dialog.frame.expire();
        chat.say_to("one more rule please", add(&format!("site{i}.com")));
        chat.say("yes");
        assert_eq!((chat.asks(), chat.open_node().as_deref()), (i + 1, Some("rule_applied")), "{words}");
        let said = chat.say(words);
        assert_eq!(chat.asks(), i + 1, "{words} started the tool: {said}");
        assert!(!said.is_empty(), "{words}");
    }
    // Any other message after a new rule is a new message.
    let mut chat = ChatLab::new();
    chat.say_to("one more rule please", add("example.com"));
    assert_eq!(chat.say_to("what do you think of it", reply("Looks good.", json!([]))), "Looks good.");
    assert_eq!(chat.asks(), 2);
    // An empty message, and an answer to a question of the app, start nothing.
    chat.say("  ");
    assert_eq!(chat.asks(), 2);
    let mut asked = ChatLab::new();
    asked.lab.thread = Thread::open();
    asked.choose("instant");
    asked.say("Do I have any rules?");
    asked.say("Yes");
    assert_eq!(asked.open_node().as_deref(), Some("ask_target_kind"));
    asked.choose("claude");
    assert!(!asked.say("Websites").is_empty());
    assert_eq!(asked.asks(), 0);
}
