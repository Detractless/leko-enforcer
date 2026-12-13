//! The target question. A create sentence that names no target opens it with its buttons; one
//! that names a kind ("create an app rule") goes straight to that kind's question. "What targets
//! can I pick?" is answered with the three kinds and the question stays (or becomes) open.

use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::block_sites::named_sites;
use crate::dialog::block_step::plain;
use crate::dialog::slots::{read_aim, read_span, Span};
use crate::dialog::spec::dialogue_flow::ask;
use crate::dialog::{spec, DialogueFrame};

const CREATE: &[&str] = &["create", "make", "add", "build", "setup"];
const DETERMINERS: &[&str] = &["a", "an", "another"];
const QUESTION_STARTS: &[&str] = &["what", "which", "how", "why", "who", "when", "where", "is", "are"];
const APP_WORDS: &[&str] = &["app", "apps", "application", "applications"];
const SITE_WORDS: &[&str] = &["website", "websites", "site", "sites"];
const DEVICE_WORDS: &[&str] = &["device", "computer", "mac"];
const WAYS_TO_ASK: &[&str] = &["can i pick", "can i choose", "kinds", "kind", "types", "pick from", "choose from", "are there"];

/// The question to open for the kind words the sentence used, or the target question itself.
fn node_for(kinds: &[&str]) -> &'static str {
    let has = |list: &[&str]| kinds.iter().any(|k| list.contains(k));
    if has(APP_WORDS) {
        "ask_app_kind"
    } else if has(SITE_WORDS) {
        "ask_website_kind"
    } else if has(DEVICE_WORDS) {
        "ask_device_action"
    } else {
        "ask_target_kind"
    }
}

/// The kind words between "a"/"an" and "rule" ("an app rule"); empty for "a new rule".
/// None when the noun phrase is not an indefinite one ("the rule", "to the rule").
fn rule_kinds<'a>(words: &[&'a str]) -> Option<Vec<&'a str>> {
    let at = words.iter().position(|w| *w == "rule" || *w == "rules")?;
    let mut kinds = Vec::new();
    for word in words[..at].iter().rev() {
        if DETERMINERS.contains(word) {
            return Some(kinds);
        }
        if APP_WORDS.iter().chain(SITE_WORDS).chain(DEVICE_WORDS).any(|k| k == word) {
            kinds.push(*word);
        } else if !matches!(*word, "whole" | "new") {
            return None;
        }
    }
    None
}

/// A create sentence with no target named: opens the target question, or the question of the
/// kind it names. None when it names a target, a length or the word block, or is a question.
pub fn open_for_create(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    if frame.draft.as_ref().is_some_and(|draft| !draft.is_applied()) {
        return None;
    }
    let said = plain(input.text);
    let words: Vec<&str> = said.split(' ').collect();
    let creates = words.iter().any(|w| CREATE.contains(w)) || words.windows(2).any(|pair| pair == ["set", "up"]);
    if !creates || words.contains(&"block") || QUESTION_STARTS.contains(&words[0]) {
        return None;
    }
    let kinds = rule_kinds(&words)?;
    let aim = read_aim(input.text, &input.apps.apps());
    let names_nothing = aim.is_empty() && aim.unknown.is_none() && !aim.delegate && named_sites(input.text).is_empty();
    if !names_nothing || read_span(input.text, &input.now.moment) != Span::Absent {
        return None;
    }
    Some(ask(frame, node_for(&kinds), &[]))
}

/// "What targets can I pick?": the three kinds, with the target question open. While that
/// question is open "What targets do I have?" and "What are my options?" ask the same thing.
pub fn what_targets(frame: &mut DialogueFrame, text: &str) -> Option<String> {
    let said = plain(text);
    let words: Vec<&str> = said.split(' ').collect();
    if !matches!(words[0], "what" | "which") {
        return None;
    }
    let open = frame.open.as_deref() == Some("ask_target_kind");
    let targets = words.contains(&"targets");
    let padded = format!(" {said} ");
    let asks = WAYS_TO_ASK.iter().any(|way| padded.contains(&format!(" {way} ")));
    if !((open && (targets || words.contains(&"options"))) || (targets && asks)) {
        return None;
    }
    frame.misses = 0;
    frame.next_open = Some("ask_target_kind".to_string());
    Some(spec::say("terms.target_kinds", &[]))
}
