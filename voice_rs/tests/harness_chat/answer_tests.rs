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

/// A chat whose Mac has today's use in its day file: two apps and a site.
fn used_today() -> ChatLab {
    let chat = ChatLab::new();
    chat.day("2026-12-10", &[("com.alpha", "Alpha", 7200), ("com.beta", "Beta", 600)], &[("news.example", 900)]);
    chat
}

const LIST: &str = "Apps today: Alpha 2h 0m, Beta 10m. Sites: news.example 15m.";

/// What the app gave the model in the second ask.
fn given(chat: &ChatLab) -> String {
    chat.request(2)["results"][0]["result"].as_str().unwrap().to_string()
}

#[test]
fn the_model_asks_for_the_full_list_and_tells_it_to_the_user() {
    let _lock = serial();
    let mut chat = used_today();
    let told = "You used Alpha for 2 hours and Beta for 10 minutes. On news.example you spent 15 minutes.";
    let ask = |of: &str| json!([{"tool": "see_usage", "of": of, "period": "today"}]);
    chat.next(&[reply("", ask("all")), reply(told, json!([]))]);
    assert_eq!(chat.say("which apps did I use today"), told);
    assert_eq!(given(&chat), LIST, "the real result, not the model's guess");
    // The words a small model writes in its place give the same list.
    for (i, of) in ["everything", "apps", "sites", "list", "ALL"].into_iter().enumerate() {
        chat.next(&[reply("", ask(of)), reply(told, json!([]))]);
        chat.say("which apps did I use today");
        assert_eq!(chat.request(4 + 2 * i)["results"][0]["result"], LIST, "{of}");
    }
}

#[test]
fn a_question_about_apps_and_sites_gets_the_list_not_only_the_total() {
    let _lock = serial();
    let mut chat = used_today();
    let mac = json!([{"tool": "see_usage", "of": "mac", "period": "today"}]);
    chat.next(&[reply("", mac.clone()), reply("Here you go.", json!([]))]);
    chat.say("what apps and sites do I use");
    assert_eq!(given(&chat), LIST);
    // A question about the total only still gets the total, and "most" still gets the top.
    chat.next(&[reply("", mac.clone()), reply("Done.", json!([]))]);
    chat.say("how long was my mac on today");
    assert_eq!(chat.request(4)["results"][0]["result"], "You spent 2 hours and 10 minutes on your Mac today.");
    chat.next(&[reply("", mac), reply("Done.", json!([]))]);
    chat.say("which apps did I use the most today");
    assert_eq!(chat.request(6)["results"][0]["result"], "Most today: Alpha 2h 0m, Beta 10m. Top site: news.example 15m.");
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
    assert_eq!(keys(&first), BTreeSet::from(["message", "talk", "rules", "time", "weekday", "apps"]));
    assert_eq!(keys(&chat.request(2)), BTreeSet::from(["message", "talk", "rules", "time", "weekday", "apps", "results"]));
    // The installed apps go by name only, so a model can name one the way this Mac does.
    assert_eq!(first["apps"], json!(["Quokka Mail", "Zebra Notes"]));
    assert_eq!((first["time"].as_str(), first["weekday"].as_str()), (Some("14:42"), Some("Thursday")));
    let sent = first["rules"].as_array().unwrap();
    assert_eq!(sent.len(), 40, "at most 40 rules");
    for rule in sent {
        assert_eq!(keys(rule), BTreeSet::from(["id", "name", "on", "target", "schedule", "seal", "pass"]));
    }
    assert_eq!((sent[0]["id"].as_str(), sent[0]["name"].as_str(), sent[0]["on"].as_bool()), (Some("yt"), Some("Block YouTube"), Some(true)));
    for ask in [1, 2] {
        let prompt = chat.prompt(ask);
        for private in ["com.example", "rules.json", "/Users/", chat.lab.dir().to_str().unwrap()] {
            assert!(!prompt.contains(private), "ask {ask} holds {private:?}");
        }
    }
}

#[test]
fn the_look_up_result_tells_the_model_that_site_time_is_not_recorded() {
    let _lock = serial();
    let mut chat = ChatLab::new();
    chat.day("2026-12-10", &[("com.vivaldi.Vivaldi", "Vivaldi", 3600)], &[]);
    // The enforcer's status, 2 seconds old: Vivaldi runs with no connected extension.
    let written_at_ms = crate::scripted_thread::start_now().moment.utc.timestamp_millis() - 2_000;
    let browser = json!({"bundle_id": "com.vivaldi.Vivaldi", "name": "Vivaldi", "pid": 7, "protection": "unprotected", "heartbeat_age_ms": null, "closing_in_s": null});
    let status = json!({"written_at_ms": written_at_ms, "armed": true, "browsers": [browser]});
    std::fs::write(chat.lab.thread.rules.with_file_name("browser-guard-status.json"), status.to_string()).unwrap();
    let ask = json!([{"tool": "see_usage", "of": "netflix.com", "period": "today"}]);
    chat.next(&[reply("", ask), reply("Site time is not recorded in Vivaldi.", json!([]))]);
    chat.say("how long was I on netflix today");
    assert_eq!(given(&chat), "Site time is not being recorded in Vivaldi. Turn on the Leko extension there.", "not an empty record");
    // With the status gone the result is the plain empty one.
    std::fs::remove_file(chat.lab.thread.rules.with_file_name("browser-guard-status.json")).unwrap();
    let ask = json!([{"tool": "see_usage", "of": "netflix.com", "period": "today"}]);
    chat.next(&[reply("", ask), reply("Nothing.", json!([]))]);
    chat.say("how long was I on netflix today");
    assert_eq!(chat.request(4)["results"][0]["result"], "I don't have any usage for netflix.com today.");
}
