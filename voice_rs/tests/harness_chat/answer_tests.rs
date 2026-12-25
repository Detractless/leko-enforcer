//! Free answers, the two look-up tools with their second ask, and what a request holds.

use std::collections::BTreeSet;

use leko_core::models::Seal;
use serde_json::{json, Value};

use crate::lab::{reply, youtube, ChatLab};
use crate::scripted_thread::{serial, site_rule};

const TALK: &str = "what do you think of my setup";

fn keys(value: &Value) -> BTreeSet<&str> {
    value.as_object().expect("an object").keys().map(String::as_str).collect()
}

#[test]
fn a_free_answer_with_no_tool_is_shown_as_it_is() {
    let _lock = serial();
    let mut chat = ChatLab::new();
    let before = chat.bytes();
    let words = "You have one rule, Block YouTube. It is on all day.";
    assert_eq!(chat.say_to(TALK, reply(words, json!([]))), words);
    assert_eq!(chat.asks(), 1, "one ask for a plain answer");
    assert!(chat.prompt(1).contains(TALK), "the message is in the request");
    assert_eq!(chat.lab.thread.said.lock().unwrap().as_slice(), [words], "said once");
    // A code fence or a sentence around the object is fine, and no "tools" at all is no tool.
    chat.text_for(2, "```json\n{\"say\": \"Fenced words.\"}\n```");
    assert_eq!(chat.say(TALK), "Fenced words.");
    chat.text_for(3, "Here you go: {\"say\": \"Late\\n words.\", \"tools\": []}");
    assert_eq!(chat.say(TALK), "Late words.", "one line");
    // A very long answer is cut.
    let long = "word ".repeat(600);
    assert_eq!(chat.say_to(TALK, reply(&long, json!([]))).chars().count(), 1200);
    assert_eq!(chat.asks(), 4);
    assert_eq!(chat.bytes(), before, "an answer changes nothing");
}

#[test]
fn a_plain_prose_reply_is_shown_as_the_answer() {
    let _lock = serial();
    let mut chat = ChatLab::new();
    let words = "YouTube is blocked all day. Do you want a break from it?";
    chat.text_for(1, words);
    assert_eq!(chat.say(TALK), words);
    assert_eq!(chat.asks(), 1);
}

#[test]
fn a_read_tool_gets_one_more_ask_with_the_real_result_and_never_a_third() {
    let _lock = serial();
    let mut chat = ChatLab::new();
    let explain = || reply("Let me guess: 9 hours.", json!([{"tool": "explain_word", "word": "seal"}]));
    chat.next(&[explain(), reply("A seal keeps a rule from being undone.", json!([]))]);
    assert_eq!(chat.say("what does seal mean here"), "A seal keeps a rule from being undone.");
    assert_eq!(chat.asks(), 2);
    let results = chat.request(2)["results"].clone();
    assert_eq!(results[0]["tool"], "explain_word");
    let line = results[0]["result"].as_str().unwrap().to_string();
    assert!(line.to_lowercase().contains("seal") && !line.contains("guess"), "the app's own words: {line}");
    assert!(chat.request(1).get("results").is_none(), "the first ask has no results");
    // A usage look-up is run by the app too; the model's guess is never what is shown.
    let usage = json!([{"tool": "see_usage", "of": "mac", "period": "today"}]);
    chat.next(&[reply("You spent 9 hours.", usage), reply("There is nothing to show yet.", json!([]))]);
    assert_eq!(chat.say("tell me about my day"), "There is nothing to show yet.");
    let usage_line = chat.request(4)["results"][0]["result"].as_str().unwrap().to_string();
    assert!(!usage_line.is_empty() && !usage_line.contains("9 hours"), "{usage_line}");
    // A second reply that asks again, cannot be read or is missing ends with the app's own line.
    chat.next(&[explain(), explain()]);
    assert_eq!(chat.say("what does seal mean here"), line);
    assert_eq!(chat.asks(), 6, "never a third ask");
    chat.next(&[explain(), json!({"nonsense": 1})]);
    assert_eq!(chat.say("what does seal mean here"), line);
    chat.next(&[explain()]);
    assert_eq!(chat.say("what does seal mean here"), line);
    assert_eq!(chat.asks(), 10);
}

#[test]
fn only_the_allowed_fields_are_sent() {
    let _lock = serial();
    let _clock = leko_voice::conversation::time_style::pretend(leko_voice::conversation::time_style::TimeStyle::Hour24, true);
    let mut rules: Vec<_> = (0..45).map(|i| site_rule(&format!("r{i}"), &format!("Rule {i}"), &["example.com"], true)).collect();
    rules[0] = youtube(Seal::NoSeal);
    let mut chat = ChatLab::with(rules);
    chat.lab.thread.install(&[("Zebra Notes", "com.example.zebra"), ("Quokka Mail", "com.example.quokka")], &["Zebra Notes"]);
    chat.next(&[reply("", json!([{"tool": "explain_word", "word": "pass"}])), reply("A short break.", json!([]))]);
    chat.say("what is a pass");
    let first = chat.request(1);
    assert_eq!(keys(&first), BTreeSet::from(["message", "talk", "rules", "time", "weekday"]));
    assert_eq!(keys(&chat.request(2)), BTreeSet::from(["message", "talk", "rules", "time", "weekday", "results"]));
    assert_eq!((first["time"].as_str(), first["weekday"].as_str()), (Some("14:42"), Some("Thursday")));
    let sent = first["rules"].as_array().unwrap();
    assert_eq!(sent.len(), 40, "at most 40 rules");
    for rule in sent {
        assert_eq!(keys(rule), BTreeSet::from(["id", "name", "on", "target", "schedule", "seal", "pass"]));
    }
    assert_eq!((sent[0]["id"].as_str(), sent[0]["name"].as_str(), sent[0]["on"].as_bool()), (Some("yt"), Some("Block YouTube"), Some(true)));
    for ask in [1, 2] {
        let prompt = chat.prompt(ask);
        for private in ["Zebra", "Quokka", "com.example", "rules.json", "/Users/", chat.lab.dir().to_str().unwrap()] {
            assert!(!prompt.contains(private), "ask {ask} holds {private:?}");
        }
    }
}
