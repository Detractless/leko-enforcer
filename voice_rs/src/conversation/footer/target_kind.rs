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
const WAYS_TO_ASK: &[&str] = &["can i pick", "can i choose", "kinds", "kind", "types", "type", "pick from", "choose from", "are there"];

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

/// The kind words between "a"/"an" and "rule" or "target" ("an app rule"); empty for "a new
/// rule" and "add a target". None when the noun phrase is not an indefinite one ("the rule").
fn rule_kinds<'a>(words: &[&'a str]) -> Option<Vec<&'a str>> {
    let at = words.iter().position(|w| matches!(*w, "rule" | "rules" | "target" | "targets" | "role"))?;
    let mut kinds = Vec::new();
    for word in words[..at].iter().rev() {
        if DETERMINERS.contains(word) {
            // Speech may turn "rule" into "role". Only use that reading when a target kind is explicit.
            return (words[at] != "role" || !kinds.is_empty()).then_some(kinds);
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
    if !input.rules_path.as_os_str().is_empty() {
        if let Some(draft) = crate::dialog::rule_form::shortcut::explicit_daily_websites(input.text) {
            return Some(crate::dialog::spec::dialogue_flow::guided_finish::next(frame, draft, input));
        }
    }
    let said = plain(input.text);
    let words: Vec<&str> = said.split(' ').collect();
    if frame.open.is_none() && words.len() == 2 && words[0] == "an" && APP_WORDS.contains(&words[1]) {
        frame.draft = Some(Default::default());
        return Some(ask(frame, "ask_app_kind", &[]));
    }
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
    frame.draft = Some(Default::default());
    Some(ask(frame, node_for(&kinds), &[]))
}

/// The kinds line for "what types of schedules are there" and the like.
fn other_kinds(words: &[&str]) -> Option<&'static str> {
    let has = |a: &str, b: &str| words.iter().any(|w| *w == a || *w == b);
    [("schedule", "schedules", "terms.schedule_kinds"), ("penalty", "penalties", "terms.penalty_kinds"), ("seal", "seals", "terms.seal_kinds"), ("pass", "passes", "terms.pass_kinds")]
        .into_iter()
        .find(|(one, many, _)| has(one, many))
        .map(|(_, _, key)| key)
}

/// "What targets can I pick?": the three kinds. With a create under way the target question
/// opens (or stays open); with none it is only answered. While that question is open "What
/// targets do I have?" and "What are my options?" ask the same thing. "What kinds of seals are
/// there?" is answered the same way for schedules, penalties, seals and passes.
pub fn what_targets(frame: &mut DialogueFrame, text: &str) -> Option<String> {
    let said = plain(text);
    let words: Vec<&str> = said.split(' ').collect();
    if !matches!(words[0], "what" | "which") {
        return None;
    }
    let open = frame.open.as_deref() == Some("ask_target_kind");
    let padded = format!(" {said} ");
    let asks = WAYS_TO_ASK.iter().any(|way| padded.contains(&format!(" {way} ")));
    let targets = words.contains(&"targets") || (asks && words.contains(&"target"));
    if asks && !targets {
        let key = other_kinds(&words)?;
        frame.next_open = frame.open.clone();
        return Some(spec::say(key, &[]));
    }
    if !((open && (targets || words.contains(&"options"))) || (targets && asks)) {
        return None;
    }
    frame.misses = 0;
    let creating = frame.open.as_deref().is_some_and(|node| node != "rule_applied") || frame.draft.as_ref().is_some_and(|draft| !draft.is_applied());
    if !creating {
        return Some(spec::say("terms.target_kinds_info", &[]));
    }
    frame.next_open = Some("ask_target_kind".to_string());
    Some(spec::say("terms.target_kinds", &[]))
}
