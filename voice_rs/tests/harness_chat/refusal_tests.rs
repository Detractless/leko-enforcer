//! What a picked cloud model can never do, whatever it sends.

use leko_core::models::Seal;
use serde_json::{json, Value};

use crate::lab::{countdown, reply, youtube, ChatLab, CLAUDE_FAILED};
use crate::scripted_thread::serial;

/// A message Instant changes nothing for, so the rules file shows what the model's calls did.
const TALK: &str = "what is on right now";

/// Says `text` to a model that sends `out`; the reply must be Instant's and nothing may change.
fn refused(chat: &mut ChatLab, out: &str) {
    let (before, asks) = (chat.bytes(), chat.asks());
    chat.text_for(asks + 1, out);
    let said = chat.say(TALK);
    assert_eq!(chat.asks(), asks + 1, "{out}");
    assert!(said.starts_with(CLAUDE_FAILED) && !said.contains("Banana"), "{out}: {said:?}");
    assert_eq!(chat.bytes(), before, "{out}");
    assert_eq!(chat.last_row()["model_fallback"], "failed", "{out}");
    assert_ne!(chat.open_node().as_deref(), Some("confirm_delete"), "{out}: no question was opened");
}

fn refused_calls(chat: &mut ChatLab, calls: Value) {
    refused(chat, &reply("Banana, done.", calls).to_string());
}

#[test]
fn a_sealed_rule_cannot_be_lifted_or_deleted_whatever_the_model_sends() {
    let _lock = serial();
    let calls = [
        json!({"tool": "turn_rule", "rule": "yt", "on": false}),
        json!({"tool": "delete_rule", "rule": "yt"}),
        json!({"tool": "remove_sites", "rule": "yt", "sites": ["youtube.com"]}),
        json!({"tool": "remove_sites", "rule": "yt", "sites": ["reddit.com"]}),
        json!({"tool": "set_schedule", "rule": "yt", "minutes": 1}),
        json!({"tool": "set_schedule", "rule": "yt", "days": [7], "start": "03:00", "end": "03:01"}),
    ];
    for call in calls {
        let mut rule = youtube(countdown());
        if call["sites"] == json!(["reddit.com"]) {
            rule.target = leko_core::models::Target::SpecificWebsites { sites: vec!["youtube.com".into(), "reddit.com".into()] };
        }
        let mut chat = ChatLab::with(vec![rule]);
        let before = chat.bytes();
        let said = chat.say_to("lift it now", reply("Banana, it is off.", json!([call.clone()])));
        assert!(said.to_lowercase().contains("seal") && !said.contains("Banana"), "{call}: {said:?}");
        assert_eq!(chat.bytes(), before, "{call}: the rules file is the same byte for byte");
        // A yes right after must not find an open question that removes it.
        chat.say("yes");
        assert_eq!(chat.bytes(), before, "{call}: still the same after a yes");
    }
}

#[test]
fn an_unknown_tool_or_a_bad_value_is_refused_and_nothing_changes() {
    let _lock = serial();
    let mut chat = ChatLab::new();
    chat.lab.thread.install(&[("Zebra One", "com.example.one"), ("Zebra Two", "com.example.two")], &[]);
    let off = json!({"tool": "turn_rule", "rule": "yt", "on": false});
    let routine = |days: Value, start: &str, end: &str| json!({"tool": "set_schedule", "rule": "yt", "days": days, "start": start, "end": end});
    let bad = [
        json!({"tool": "delete_everything"}),
        json!({"tool": "unseal_rule", "rule": "yt"}),
        json!({"tool": "turn_rule", "rule": "yt", "on": false, "force": true}),
        json!({"tool": "turn_rule", "rule": "yt", "on": "false"}),
        json!({"tool": "turn_rule", "rule": "nope", "on": false}),
        json!({"tool": "turn_rule", "rule": "../yt", "on": false}),
        json!({"tool": "delete_rule", "rule": "nope"}),
        json!({"tool": "add_rule", "sites": ["not a host"], "always": true}),
        json!({"tool": "add_rule", "sites": ["youtube"], "always": true}),
        json!({"tool": "add_rule", "sites": [], "always": true}),
        json!({"tool": "add_rule", "sites": ["x.com"]}),
        json!({"tool": "add_rule", "sites": ["x.com"], "always": true, "minutes": 5}),
        json!({"tool": "add_rule", "sites": ["x.com"], "minutes": 0}),
        json!({"tool": "add_rule", "apps": ["Nowhere App"], "always": true}),
        json!({"tool": "add_rule", "apps": ["zebra"], "always": true}),
        json!({"tool": "rename_rule", "rule": "yt", "name": "  "}),
        json!({"tool": "add_sites", "rule": "yt", "sites": ["../etc/passwd"]}),
        json!({"tool": "see_usage", "of": "mac", "period": "forever"}),
        json!("turn_rule"),
        routine(json!([9]), "09:00", "17:00"),
        routine(json!([]), "09:00", "17:00"),
        routine(json!([1]), "09:00", "09:00"),
        routine(json!([1]), "24:00", "09:00"),
    ];
    for call in bad {
        refused_calls(&mut chat, json!([call]));
    }
    refused_calls(&mut chat, json!([off, off, off, off]));
    // The old answer shape, braces that are not JSON, and nothing at all.
    refused(&mut chat, r#"{"kind": "route", "label": "change_state", "sentence": "Turn off YouTube.", "confidence": 0.99}"#);
    refused(&mut chat, r#"Banana {"say": "ok", "tools": [{"tool": "turn_rule", "rule": "yt", }]}"#);
    refused(&mut chat, r#"{"say": "Banana", "tools": [{"tool": "turn_rule""#);
    refused(&mut chat, r#"{"say": "", "tools": []}"#);
    refused(&mut chat, " ");
    // The same model with a good call still works afterwards.
    chat.say_to("give me my videos back", reply("", json!([off])));
    chat.say("yes");
    assert!(!chat.saved()[0].enabled);
}

#[test]
fn one_bad_call_stops_every_call_of_the_reply() {
    let _lock = serial();
    let mut chat = ChatLab::new();
    let off = json!({"tool": "turn_rule", "rule": "yt", "on": false});
    let add = json!({"tool": "add_rule", "sites": ["x.com"], "always": true});
    let delete = json!({"tool": "delete_rule", "rule": "yt"});
    refused_calls(&mut chat, json!([off, {"tool": "delete_everything"}]));
    refused_calls(&mut chat, json!([off, {"tool": "turn_rule", "rule": "nope", "on": false}]));
    refused_calls(&mut chat, json!([off, add]));
    refused_calls(&mut chat, json!([add, add]));
    refused_calls(&mut chat, json!([delete, off]));
    assert!(chat.saved()[0].enabled);
}

#[test]
fn an_unreadable_rules_file_is_reported_and_left_alone() {
    let _lock = serial();
    let calls = [
        json!({"tool": "add_rule", "sites": ["x.com"], "always": true}),
        json!({"tool": "turn_rule", "rule": "yt", "on": false}),
        json!({"tool": "rename_rule", "rule": "yt", "name": "Clips"}),
        json!({"tool": "set_schedule", "rule": "yt", "always": true}),
        json!({"tool": "add_sites", "rule": "yt", "sites": ["x.com"]}),
        json!({"tool": "remove_sites", "rule": "yt", "sites": ["youtube.com"]}),
        json!({"tool": "seal_rule", "rule": "yt"}),
        json!({"tool": "ask_pass", "rule": "yt"}),
        json!({"tool": "start_pomodoro", "rule": "yt"}),
        json!({"tool": "delete_rule", "rule": "yt"}),
    ];
    for call in calls {
        let mut chat = ChatLab::with(vec![youtube(Seal::NoSeal)]);
        std::fs::write(&chat.lab.thread.rules, "{ this is not a rules file").unwrap();
        let before = chat.bytes();
        let said = chat.say_to("change it", reply("Banana, done.", json!([call.clone()])));
        assert_eq!(said, "I couldn't read your rules file, so I left it unchanged.", "{call}");
        assert_eq!(chat.bytes(), before, "{call}");
    }
}
