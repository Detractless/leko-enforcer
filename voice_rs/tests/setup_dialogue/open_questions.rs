//! Every question Maeve asks really opens with its buttons, natural answers land, and a question
//! with buttons stays answerable for 15 minutes while plain context still lasts 50 seconds.

use std::path::Path;

use leko_voice::conversation::footer_of;
use leko_voice::dialog::spec::{self, dialogue_flow::text_turn};
use serde_json::Value;

use crate::{Said, Thread};

const CREATES: &[&str] =
    &["I would like to create a rule.", "Make a new rule", "Add a rule", "Set up a rule", "I would like to add a target", "Set up a target"];

fn labels(thread: &Thread) -> Vec<String> {
    let footer = footer_of(&thread.ctx);
    footer["options"].as_array().unwrap().iter().map(|o| o["label"].as_str().unwrap().to_string()).collect()
}

fn footer_node(thread: &Thread) -> Option<String> {
    footer_of(&thread.ctx)["node"].as_str().map(str::to_string)
}

fn open(thread: &Thread) -> Option<&str> {
    thread.ctx.dialog.frame.open.as_deref()
}

/// A picked option's words as one turn, the way the footer bridge runs it. None when the question
/// was not open.
fn pick(thread: &mut Thread, node: &str, words: &str) -> Option<String> {
    let tts = Said(thread.said.clone());
    let none = Path::new("");
    text_turn::run(&thread.router, &tts, &mut thread.ctx, Some(node), words, &thread.rules, none, none, None).unwrap().and_then(|r| r.speech)
}

/// AC-001: "a create sentence without block opens the target question with its buttons"
#[test]
fn a_create_sentence_without_block_opens_the_target_question_with_its_buttons() {
    for text in CREATES {
        let mut thread = Thread::open();
        assert_eq!(thread.say(text), spec::node_say("ask_target_kind", &[]), "{text}");
        assert_eq!(open(&thread), Some("ask_target_kind"), "{text}: the frame's open node");
        assert_eq!(footer_node(&thread).as_deref(), Some("ask_target_kind"), "{text}: the footer node");
        assert_eq!(labels(&thread), ["Apps", "Websites", "Whole Device"], "{text}");
        assert_eq!(thread.say("An app."), spec::node_say("ask_app_kind", &[]), "{text}: the next turn");
        assert_eq!(open(&thread), Some("ask_app_kind"), "{text}");
        assert!(!thread.rules.exists(), "{text}: nothing is saved");
    }
    println!("a create sentence without block opens the target question with its buttons: ok");
}

/// The sentences every create and change reply is checked on.
const PHRASES: &[&str] = &[
    "I would like to create a rule.", "Make a new rule", "Add a rule", "Set up a rule", "Create a rule", "Block it for an hour",
    "Create a block", "Block for two hours", "for two hours", "I would like to create an app rule", "create a website rule",
    "create a whole device rule", "create a device rule", "What targets can I pick?", "Block something", "Block",
    "Turn off YouTube", "Delete the YouTube rule", "Seal the YouTube rule", "Change my rule",
];

/// AC-002: "a question is never spoken without being opened"
#[test]
fn a_question_is_never_spoken_without_being_opened() {
    let spec = spec::default_spec();
    for text in PHRASES {
        let mut thread = Thread::with(vec![crate::youtube(leko_core::models::Seal::NoSeal)]);
        let reply = thread.say(text);
        for (id, _) in spec.nodes.iter().filter(|(_, node)| !node.options.is_empty()) {
            if reply == spec::node_say(id, &[]) {
                assert_eq!(open(&thread), Some(id.as_str()), "{text}: spoke {id} without opening it");
                assert_eq!(footer_node(&thread).as_deref(), Some(id.as_str()), "{text}: no footer for {id}");
            }
        }
    }
    // No source file may speak a question that has buttons without opening it.
    let with_options: Vec<&String> = spec.nodes.iter().filter(|(_, n)| !n.options.is_empty()).map(|(id, _)| id).collect();
    let mut stack = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                let source: String = text.lines().filter(|line| !line.trim_start().starts_with("//")).collect();
                for id in &with_options {
                    let call = format!("node_say(\"{id}\"");
                    assert!(!source.contains(&call), "{} speaks {id} without opening it", path.display());
                }
            }
        }
    }
    println!("a question is never spoken without being opened: ok");
}

/// AC-003: "a create sentence that names the kind opens that kind's question"
#[test]
fn a_create_sentence_that_names_the_kind_opens_that_kinds_question() {
    let cases: [(&str, &str, &[&str]); 5] = [
        ("I would like to create an app rule", "ask_app_kind", &["Specific Apps", "Allow-Only Apps"]),
        ("create a website rule", "ask_website_kind", &["Specific Websites", "Topic-Detected Websites", "Allow-Only Websites", "Custom Website Rule"]),
        ("create a whole device rule", "ask_device_action", &["Lock Screen", "Log Off", "Restart", "Shut Down"]),
        ("create a device rule", "ask_device_action", &["Lock Screen", "Log Off", "Restart", "Shut Down"]),
        ("Create a rule for Vivaldi", "", &[]),
    ];
    for (text, node, options) in cases {
        let mut thread = Thread::open();
        thread.install(&[("Vivaldi", "com.vivaldi.Vivaldi")]);
        let reply = thread.say(text);
        if node.is_empty() {
            assert_ne!(open(&thread), Some("ask_target_kind"), "{text}: the target is named, so no target question");
            continue;
        }
        assert_eq!(reply, spec::node_say(node, &[]), "{text}");
        assert_eq!(open(&thread), Some(node), "{text}");
        assert_eq!(footer_node(&thread).as_deref(), Some(node), "{text}");
        assert_eq!(labels(&thread), options, "{text}");
    }
    println!("a create sentence that names the kind opens that kind's question: ok");
}

/// AC-004: "every natural target answer picks its option"
#[test]
fn every_natural_target_answer_picks_its_option() {
    let answers: [(&str, &[&str]); 3] = [
        ("ask_app_kind", &["app", "an app", "apps", "application", "an application"]),
        ("ask_website_kind", &["website", "a website", "websites", "site", "a site"]),
        ("ask_device_action", &["whole device", "device", "the device", "mac", "my mac", "computer", "whole computer"]),
    ];
    for (node, phrases) in answers {
        for phrase in phrases {
            let mut thread = Thread::open();
            thread.say("Make a new rule");
            assert_eq!(thread.say(phrase), spec::node_say(node, &[]), "{phrase}");
            assert_eq!(open(&thread), Some(node), "{phrase}");
        }
    }
    println!("every natural target answer picks its option: ok");
}

/// AC-005: "asking what targets there are lists the three kinds and keeps the question open"
#[test]
fn asking_what_targets_there_are_lists_the_three_kinds_and_keeps_the_question_open() {
    let kinds = spec::say("terms.target_kinds", &[]);
    for kind in ["Apps", "Websites", "Whole Device"] {
        assert!(kinds.contains(kind), "{kinds}");
    }
    for text in ["What targets can I pick?", "What targets do I have?", "What are my options?"] {
        let mut thread = Thread::open();
        thread.say("Make a new rule");
        assert_eq!(thread.say(text), kinds, "{text}");
        assert_eq!(open(&thread), Some("ask_target_kind"), "{text}: the question stays open");
        assert_eq!(labels(&thread), ["Apps", "Websites", "Whole Device"], "{text}: same 3 buttons");
    }
    // With no rule being made the kinds are only answered: nothing asks "What target should I use?".
    for text in ["What targets can I pick from?", "What kinds of targets are there?"] {
        let mut thread = Thread::open();
        assert_eq!(thread.say(text), spec::say("terms.target_kinds_info", &[]), "{text}");
        assert_eq!(open(&thread), None, "{text}: no question was open, and none opens");
    }
    println!("asking what targets there are lists the three kinds and keeps the question open: ok");
}

/// Live feedback: a natural cancel ends the question, and a question asked mid-way is answered
/// while the open question stays open.
#[test]
fn a_natural_cancel_ends_the_question_and_a_side_question_keeps_it_open() {
    let cancels = spec::default_spec().lists["general.cancel"].clone();
    for text in ["None, never mind.", "Nevermind", "Forget about it", "Cancel it please"] {
        let mut thread = Thread::open();
        thread.say("Make a new rule");
        let reply = thread.say(text);
        assert!(cancels.contains(&reply), "{text}: {reply}");
        assert_eq!(open(&thread), None, "{text}: the question closed");
    }
    let mut thread = Thread::open();
    thread.say("Make a new rule");
    assert_eq!(thread.say("What types of schedules are there?"), spec::say("terms.schedule_kinds", &[]));
    assert_eq!(open(&thread), Some("ask_target_kind"), "the target question stays open");
    assert_eq!(thread.say("An app."), spec::node_say("ask_app_kind", &[]), "and still takes its answer");
    println!("a natural cancel ends the question and a side question keeps it open: ok");
}

/// Live feedback: delete all lists the unsealed rules and asks once; a sealed rule is kept.
#[test]
fn delete_all_rules_asks_once_and_keeps_sealed_rules() {
    let sealed = crate::site_rule("rd", "Block Reddit", &["reddit.com"], crate::COUNTDOWN);
    let mut thread = Thread::with(vec![crate::youtube(leko_core::models::Seal::NoSeal), sealed]);
    let reply = thread.say("Delete all rules");
    // Two sentences at most: the question, then the rule the seal keeps. The card names what goes.
    assert_eq!(reply, "Delete every rule without a seal? The seal blocks deleting Block Reddit.");
    let card = thread.ctx.dialog.frame.payload.clone().expect("the delete card");
    assert_eq!(card["delete_confirm"]["rules"][0]["name"], "Block YouTube");
    assert_eq!(card["delete_confirm"]["rules"].as_array().unwrap().len(), 1, "the sealed rule is not listed");
    assert_eq!(thread.saved().len(), 2, "asking deletes nothing");
    thread.say("yes");
    let left: Vec<String> = thread.saved().iter().map(|r| r.id.clone()).collect();
    assert_eq!(left, ["rd"], "only the sealed rule is left");

    // A new rule never takes the name of one already saved.
    let mut named = Thread::with(vec![crate::youtube(leko_core::models::Seal::NoSeal)]);
    named.say("Block YouTube for 1 hour");
    let names: Vec<String> = named.saved().iter().map(|r| r.name.to_lowercase()).collect();
    assert_eq!(names.len(), 2);
    assert_ne!(names[0], names[1], "{names:?}");
    println!("delete all rules asks once and keeps sealed rules: ok");
}

/// AC-007: "an open question lasts fifteen minutes and plain context still lasts fifty seconds"
#[test]
fn an_open_question_lasts_fifteen_minutes_and_plain_context_still_lasts_fifty_seconds() {
    assert_eq!(leko_voice::turn_context::QUESTION_TTL_SECS, 900);
    let mut in_time = Thread::open();
    in_time.say("Make a new rule");
    in_time.clock.advance(14 * 60 + 59);
    assert_eq!(footer_of(&in_time.ctx)["ttl_s"], Value::from(1u64), "one second is left");
    assert_eq!(pick(&mut in_time, "ask_target_kind", "Apps"), Some(spec::node_say("ask_app_kind", &[])), "a pick at 14:59 lands");

    let mut late = Thread::open();
    late.say("Make a new rule");
    late.clock.advance(15 * 60 + 1);
    assert_eq!(pick(&mut late, "ask_target_kind", "Apps"), None, "a pick at 15:01 does not land");
    assert_eq!(footer_node(&late), None, "the dead question's footer was emptied");

    // Plain context, with no question open, still expires after 50 seconds.
    let mut plain = Thread::open();
    plain.say("Hello");
    assert_eq!(open(&plain), None);
    plain.clock.advance(51);
    assert!(plain.ctx.is_expired(plain.ctx.clock.instant()), "a reply with no question expires after 50 seconds");
    let mut asking = Thread::open();
    asking.say("Make a new rule");
    asking.clock.advance(51);
    assert!(!asking.ctx.is_expired(asking.ctx.clock.instant()), "a question is still open after 50 seconds");
    println!("an open question lasts fifteen minutes and plain context still lasts fifty seconds: ok");
}
