//! The last two guided questions before a rule is saved: the penalty for app rules and the rule
//! name. Nothing is saved in guided setup until the name was chosen, so no rule is named silently.

use std::path::Path;

use leko_core::models::{Penalty, Sharing, UsageLimit};
use leko_core::store::rules_migration::{padded_id, read_next_rule_number};

use crate::dialog::actions::apply_rule::{default_name, opened_targets};
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::rule_draft::{NameChoice, RuleDraft};
use crate::dialog::spec;
use crate::dialog::spec::dialogue_flow::ladder::choose;
use crate::dialog::spec::dialogue_flow::{ask, draft_of, miss};
use crate::seal_gate::load_rules;

/// The longest name a typed or spoken answer may give.
const MAX_NAME: usize = 60;

/// Words that lead a spoken name and are not part of it.
const LEADS: &[&str] = &["call it", "name it", "its called", "it's called", "call the rule", "the name is", "name", "use"];

/// The id the next saved rule gets, read without taking the number.
pub fn preview_id(rules_path: &Path) -> String {
    let taken: Vec<String> = load_rules(rules_path).map(|store| store.rules.iter().map(|rule| rule.id.clone()).collect()).unwrap_or_default();
    let mut number = read_next_rule_number(rules_path).unwrap_or(1).max(1);
    while taken.contains(&padded_id(number)) {
        number += 1;
    }
    padded_id(number)
}

/// True when the draft is a time limit on two or more websites and shared or separate is not
/// answered yet. A one-site rule, an app rule or a session limit never asks.
pub fn asks_sharing(draft: &RuleDraft) -> bool {
    matches!(draft.usage, Some(UsageLimit::TimeLimit { .. }))
        && draft.sites.len() >= 2
        && draft.apps.is_empty()
        && draft.packs.is_empty()
        && draft.topics.is_empty()
        && draft.device.is_none()
        && !draft.allow_only
        && !draft.sharing_asked
}

/// The next unanswered question for a draft whose schedule is known; opens the review once all are
/// answered. Nothing is saved before Save Rule.
pub fn next(frame: &mut DialogueFrame, draft: RuleDraft, input: &TurnIn) -> String {
    if asks_sharing(&draft) {
        frame.draft = Some(draft);
        return ask(frame, "ask_limit_sharing", &[]);
    }
    if !draft.apps.is_empty() && draft.penalty.is_none() {
        let target = opened_targets(&draft);
        frame.draft = Some(draft);
        return ask(frame, "ask_penalty", &[("target", &target)]);
    }
    if draft.name.is_none() {
        let default = default_name(&preview_id(input.rules_path));
        frame.draft = Some(draft);
        return ask(frame, "ask_rule_name", &[("default", &default)]);
    }
    crate::dialog::rule_form::review_step::open(frame, draft)
}

/// The words of a typed or spoken name without the "call it" lead, quotes or a trailing stop.
pub fn clean_typed_name(text: &str) -> String {
    let edge = |c: char| matches!(c, '"' | '\'' | '.' | '!' | '?' | ',');
    let mut name = text.trim().trim_matches(edge).trim().to_string();
    let lower = name.to_lowercase();
    for lead in LEADS {
        if let Some(rest) = lower.strip_prefix(&format!("{lead} ")) {
            name = name[name.len() - rest.len()..].trim().to_string();
            break;
        }
    }
    name.trim_matches(edge).chars().take(MAX_NAME).collect::<String>().trim().to_string()
}

/// Words that ask for the default name, and the small words that may stand around them.
const WANTS_DEFAULT: &[&str] = &["default", "anything", "whatever"];
const DEFAULT_FILLER: &[&str] = &[
    "something", "the", "a", "any", "name", "one", "just", "is", "fine", "use", "it", "s", "its", "sounds", "good", "to", "you",
    "for", "me", "i", "im", "am", "really", "honestly", "that", "ok", "okay", "with", "like", "want", "think", "please", "well", "oh",
    "um", "uh", "so", "then", "best", "seems", "right",
];
/// Answers that leave the name to Leko. Each is whole plain words.
const YOU_CHOOSE: &[&str] = &[
    "you pick", "you choose", "you decide", "up to you", "i don t care", "i dont care", "i do not care", "doesn t matter", "doesnt matter",
    "does not matter", "don t care", "dont care", "no name", "skip", "surprise me", "not sure", "no preference",
    "works for me",
];

/// The name a typed or spoken answer gives. No name, or words that only ask for the default
/// ("something default", "whatever sounds good to you", "you pick"), is the default name and
/// never a rule called that.
pub fn name_choice(text: &str) -> NameChoice {
    let typed = clean_typed_name(text);
    let mut said = format!(" {} ", crate::dialog::block_step::plain(&typed));
    let mut left_to_leko = false;
    for phrase in YOU_CHOOSE {
        let whole = format!(" {phrase} ");
        while said.contains(&whole) {
            said = said.replacen(&whole, " ", 1);
            left_to_leko = true;
        }
    }
    let words: Vec<&str> = said.split_whitespace().collect();
    let asks_default = (left_to_leko || words.iter().any(|w| WANTS_DEFAULT.contains(w)))
        && words.iter().all(|w| WANTS_DEFAULT.contains(w) || DEFAULT_FILLER.contains(w));
    if typed.is_empty() || asks_default {
        return NameChoice::Default;
    }
    NameChoice::Typed(typed)
}

/// The answer to the penalty or name question.
pub fn answer(frame: &mut DialogueFrame, node_id: &str, input: &TurnIn) -> Option<String> {
    let node = spec::node(node_id)?;
    let rung = choose(&node, node_id, input.text, 4);
    let mut draft = draft_of(frame);
    if node_id == "ask_penalty" {
        draft.penalty = match rung.as_deref() {
            Some("force_close_penalty") => Some(Penalty::ForceClosePenalty),
            Some("force_minimize_penalty") => Some(Penalty::ForceMinimize),
            _ => {
                let target = opened_targets(&draft);
                frame.draft = Some(draft);
                return miss(frame, node_id, &[("target", &target)]);
            }
        };
    } else if node_id == "ask_limit_sharing" {
        let chosen = match rung.as_deref() {
            Some("limit_shared") => Sharing::Shared,
            Some("limit_separate") => Sharing::Separate,
            _ => {
                frame.draft = Some(draft);
                return miss(frame, node_id, &[]);
            }
        };
        if let Some(UsageLimit::TimeLimit { sharing, .. }) = draft.usage.as_mut() {
            *sharing = chosen;
        }
        draft.sharing_asked = true;
    } else {
        // "type a name" asks for the name itself; it is not the name.
        let wants_to_type = ["a name", "type a name", "type name", "my own name", "custom name", "another name"];
        if rung.is_none() && wants_to_type.contains(&clean_typed_name(input.text).to_lowercase().as_str()) {
            let default = default_name(&preview_id(input.rules_path));
            frame.draft = Some(draft);
            return Some(ask(frame, node_id, &[("default", &default)]));
        }
        draft.name = Some(match rung.as_deref() {
            Some("use_default_name") => NameChoice::Default,
            _ => match name_choice(input.text) {
                // The default's own words ("rule 001") are the default too.
                NameChoice::Typed(typed) if typed.eq_ignore_ascii_case(&default_name(&preview_id(input.rules_path))) => NameChoice::Default,
                choice => choice,
            },
        });
    }
    frame.open = None;
    frame.misses = 0;
    Some(next(frame, draft, input))
}
