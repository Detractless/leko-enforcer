//! editable-maeve-dialogue-spec: everything Maeve says lives in `core/dialogue/maeve.toml`.
//! These are the default file checks; the live file, flows and text turns have their own files.

mod app_question;
mod flows;
mod guardrail;
mod live_file;
mod scripted_thread;
mod text_turns;
mod word_checks;

use std::collections::BTreeSet;

use leko_voice::dialog::spec::{self, DEFAULT_SOURCE};

use scripted_thread::{serial, Thread};

/// The nodes the default file must hold: every question Maeve can leave open.
const NODES: [&str; 27] = [
    "offer_first_rule", "confirm_rule", "offer_rule", "clash", "confirm_seal_until", "confirm_seal_countdown",
    "confirm_delete", "focus_turn_on", "focus_rule", "urge_offer_site", "ask_target_kind", "ask_app_kind", "ask_website_kind",
    "ask_device_action", "pick_site", "pick_app", "pick_topic", "speak_custom", "ask_schedule", "ask_time_kind",
    "ask_one_time_length", "ask_routine_hours", "ask_usage_kind", "ask_time_limit", "ask_session_limit", "rule_applied",
    "ask_pass_kind",
];

/// The offers. Each is answered in the user's own words ("yes", "no thanks"), so it has no options.
const OFFERS: [&str; 5] = ["offer_first_rule", "offer_rule", "focus_turn_on", "focus_rule", "urge_offer_site"];

/// Every quoted name that follows `marker` in the Rust code of `src`.
fn names_after(marker: &str) -> BTreeSet<String> {
    let mut files = Vec::new();
    guardrail::rust_files(&word_checks::crate_root().join("src"), &mut files);
    let mut found = BTreeSet::new();
    for file in files {
        let text = std::fs::read_to_string(file).unwrap();
        for (at, _) in text.match_indices(marker) {
            let rest = &text[at + marker.len()..];
            if let Some(name) = rest.split('"').next().filter(|n| !n.is_empty() && n.len() < 60 && !n.contains(['{', ' ', '\\'])) {
                found.insert(name.to_string());
            }
        }
    }
    found
}

/// AC-001: "the default file holds every reply and every open question"
#[test]
fn the_default_file_holds_every_reply_and_every_open_question() {
    let on_disk = std::fs::read_to_string(word_checks::crate_root().join("../core/dialogue/maeve.toml")).unwrap();
    assert_eq!(DEFAULT_SOURCE, on_disk, "the default is compiled in from core/dialogue/maeve.toml");
    let words = spec::default_spec();
    assert!(words.texts.len() >= 200, "{} sentences", words.texts.len());
    assert!(words.texts.values().all(|text| !text.trim().is_empty()), "an empty sentence");

    // Every key the code asks for is in the file.
    let asked: BTreeSet<String> = names_after("say(\"").into_iter().filter(|key| key.contains('.')).collect();
    assert!(asked.len() > 100, "only {} keys found in src", asked.len());
    let missing: Vec<_> = asked.iter().filter(|key| !words.texts.contains_key(*key)).collect();
    assert!(missing.is_empty(), "keys the code speaks that the file lacks: {missing:?}");
    let questions = names_after("node_say(\"");
    assert!(!questions.is_empty(), "no questions found in src");
    let lacking: Vec<_> = questions.iter().filter(|id| !words.nodes.contains_key(*id)).collect();
    assert!(lacking.is_empty(), "questions the code asks that the file lacks: {lacking:?}");

    // Every open question is a node with a sentence and fully described options.
    let nodes: BTreeSet<&str> = words.nodes.keys().map(String::as_str).collect();
    for id in NODES {
        assert!(nodes.contains(id), "node {id} is missing from the default");
    }
    let known = |next: &str| next == "apply" || next == "end" || nodes.contains(next);
    for (id, node) in &words.nodes {
        if node.route.is_some() {
            continue;
        }
        assert!(!node.say.trim().is_empty(), "{id} says nothing");
        assert_eq!(node.options.is_empty(), OFFERS.contains(&id.as_str()), "{id}: only an offer has no options");
        for option in &node.options {
            assert!(!option.id.is_empty() && !option.label.is_empty(), "{id}: an option lacks an id or label");
            assert!(["select", "type", "upload"].contains(&option.mode.as_str()), "{id}.{}: mode {}", option.id, option.mode);
            if let Some(next) = &option.next {
                assert!(known(next), "{id}.{} leads to unknown node {next}", option.id);
            }
            if option.mode != "select" {
                assert!(option.hears.is_empty(), "{id}.{}: only select options listen for words", option.id);
            }
        }
    }
    for id in ["ask_target_kind", "ask_schedule", "rule_applied"] {
        for option in &words.nodes[id].options {
            assert!(option.next.is_some(), "{id}.{} must say where it leads", option.id);
            assert!(!option.hears.is_empty() || option.mode != "select", "{id}.{} has no words it hears", option.id);
        }
    }
    println!("the default file holds every reply and every open question: ok");
}

/// What the thread looks like after each turn: the open question and the saved rules.
fn trace(thread: &mut Thread) -> (Vec<String>, Vec<String>) {
    let (mut steps, mut replies) = (Vec::new(), Vec::new());
    let talk = [
        "Do I have any rules?", "Yes", "a website", "Reddit", "one hour", "Add seal", "Yes", "Add YouTube too", "Undo that",
        "Make it 2 hours", "Turn off Block Reddit", "Delete Block Reddit", "Yes", "Block something", "an app", "never mind",
    ];
    for said in talk {
        replies.push(thread.say(said));
        let rules: Vec<String> = thread
            .saved()
            .into_iter()
            .map(|r| format!("{:?} {:?} {:?} {:?} {}", r.target, r.seal, r.schedule, r.penalty, r.enabled))
            .collect();
        steps.push(format!("{said} -> open {:?} rules {rules:?}", thread.open_node()));
    }
    (steps, replies)
}

/// AC-003: "editing a reply sentence never changes what Maeve does"
#[test]
fn editing_a_reply_sentence_never_changes_what_maeve_does() {
    let _lock = serial();
    spec::detach();
    let (plain, plain_replies) = trace(&mut Thread::open());

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("maeve-dialogue.toml");
    std::fs::write(&path, word_checks::reworded_source()).unwrap();
    spec::attach(&path);
    let (reworded, reworded_replies) = trace(&mut Thread::open());
    let spoken = spec::say("general.cancel", &[]);
    spec::detach();

    assert!(spoken.starts_with("Reworded here"), "the live file is in use: {spoken}");
    assert!(reworded_replies.iter().any(|r| r.contains("Reworded here")), "the new words were spoken: {reworded_replies:?}");
    assert_ne!(plain_replies, reworded_replies, "the words changed");
    assert_eq!(plain, reworded, "what Maeve does is the same on any words");
    println!("editing a reply sentence never changes what Maeve does: ok");
}

/// AC-016: "the default words match today's replies except the approved edits"
#[test]
fn the_default_words_match_todays_replies_except_the_approved_edits() {
    let problems = word_checks::old_sentence_problems();
    assert!(problems.is_empty(), "{} sentences differ:\n{}", problems.len(), problems.join("\n"));
    println!("the default words match today's replies except the approved edits: ok");
}

/// AC-017: "default replies are short dash free and every slot is known"
#[test]
fn default_replies_are_short_dash_free_and_every_slot_is_known() {
    let problems = word_checks::reply_problems();
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));
    println!("default replies are short dash free and every slot is known: ok");
}

/// AC-018: "the layout rules hold and protected paths are untouched"
#[test]
fn the_layout_rules_hold_and_protected_paths_are_untouched() {
    let problems = word_checks::layout_problems();
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));
    println!("the layout rules hold and protected paths are untouched: ok");
}
