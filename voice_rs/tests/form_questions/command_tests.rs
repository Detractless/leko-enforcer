//! AC-014 and AC-018 of `model-hears-everything`: on the review card and the saved-rule card the
//! words "save", "seal", "pass", "cancel" and "discard" act in a short command only, a question
//! that names two words gets both meanings, and no spoken line calls a rule "a block".

use leko_voice::dialog::spec;
use leko_voice::dialog::term_help::terms;

use crate::question_tests::{held, instant};
use crate::scripted_thread::serial;
use crate::waiting_cards::{snapshot, tap};

/// Sentences that hold a command word and are no command.
const SENTENCES: [&str; 4] = ["I am not sure about the seal", "I don't want to discard this", "the pass thing seems odd to me", "is it bad if I never save"];

/// Short commands of each card, and the button each one stands for.
const COMMANDS: [(&str, &str, &str); 7] = [
    ("review", "save it", "Save Rule"),
    ("review", "seal it", "Add Seal"),
    ("review", "save it and add a seal", "Add Seal"),
    ("review", "add a pass please", "Add Pass"),
    ("review", "Okay, save the rule.", "Save Rule"),
    ("saved", "add a seal", "Add Seal"),
    ("saved", "add a pass please", "Add Pass"),
];

/// AC-014: "a command word inside a sentence saves and drops nothing"
#[test]
fn a_command_word_inside_a_sentence_saves_and_drops_nothing() {
    let _lock = serial();
    for (state, command, button) in COMMANDS {
        let (mut spoken, mut tapped) = (instant(state), instant(state));
        let before = snapshot(&spoken);
        spoken.say(command);
        tap(&mut tapped, button).expect("the button is offered");
        assert_eq!(snapshot(&spoken), snapshot(&tapped), "{state}: {command:?} does what {button:?} does");
        assert_ne!(snapshot(&spoken), before, "{state}: {command:?} acts");
    }
    // "discard it" drops the rule so far, as today.
    let mut chat = instant("review");
    chat.say("discard it");
    assert!(held(&snapshot(&chat)).contains("draft None"), "discard it drops the rule so far");
    // "seal it" at a saved rule asks for the seal, as today, and seals nothing before the yes.
    let mut chat = instant("saved");
    let before = snapshot(&chat);
    chat.say("seal it");
    assert!(snapshot(&chat).contains("waits Some(Seal"), "seal it asks for the seal");
    assert_eq!(held(&snapshot(&chat)), held(&before), "nothing is sealed before the yes");

    for state in ["review", "saved"] {
        for sentence in SENTENCES {
            let mut chat = instant(state);
            let before = snapshot(&chat);
            let said = chat.say(sentence);
            let after = snapshot(&chat);
            assert_eq!(held(&after), held(&before), "{state}: {sentence:?} saved or dropped something. It said: {said}");
            // The review card always waits on. A saved rule is safe already: its card waits on, or
            // the usual help answered and nothing waits. No seal or pass step ever opens.
            let open = chat.open_node();
            let waits = open == instant(state).open_node() || (state == "saved" && open.is_none());
            assert!(waits, "{state}: {sentence:?} opened {open:?}. It said: {said}");
        }
    }
    println!("a command word inside a sentence saves and drops nothing: ok");
}

/// AC-018: "two words get both meanings and no line calls a rule a block"
#[test]
fn two_words_get_both_meanings_and_no_line_calls_a_rule_a_block() {
    let _lock = serial();
    let first = |word: &str| terms::named(word).expect("a term").spoken.split_inclusive(". ").next().unwrap().trim().to_string();
    let (seal, pass) = (first("seal"), first("pass"));
    for state in ["review", "saved"] {
        for question in ["what's a seal versus a pass", "difference between a seal and a pass", "What is the difference between a pass and a seal?"] {
            let mut chat = instant(state);
            let before = snapshot(&chat);
            let said = chat.say(question);
            assert!(said.contains(&seal) && said.contains(&pass), "{state}: {question:?} gets both meanings: {said}");
            assert_eq!(said.matches(". ").count() + 1, 2, "{state}: two sentences: {said}");
            assert_eq!(held(&snapshot(&chat)), held(&before), "{state}: {question:?} saved or changed something");
        }
    }

    // Every spoken line of the dialogue file: "block" is something Leko does, never a thing.
    let things = ["a block", "the block", "that block", "this block", "your block", "my block", "new block", "every block", "each block", "one block", "no block", "block on", "block is", "block was", "blocks are", "blocks were", "your blocks", "the blocks", "these blocks", "those blocks"];
    let words = spec::default_spec();
    let lines: Vec<&String> = words.texts.values().chain(words.nodes.values().map(|node| &node.say)).collect();
    assert!(lines.len() > 200, "only {} lines were read", lines.len());
    for line in lines {
        let plain = format!(" {} ", leko_voice::dialog::block_step::plain(line));
        // "the block list" names a list, and "... that blocks ..." is the verb.
        let found: Vec<&&str> = things.iter().filter(|thing| plain.contains(&format!(" {thing} "))).collect();
        assert!(found.is_empty(), "the line {line:?} uses \"block\" as a thing: {found:?}");
    }
    println!("two words get both meanings and no line calls a rule a block: ok");
}
