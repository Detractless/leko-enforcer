//! The Continue chip after a vocabulary question. "What is a pass?" in the middle of a rule setup
//! or an edit is answered with the definition, and a plain chip brings the same step or the same
//! edit card back, staged changes included. With nothing open there is no chip.

use super::staged_edits;
use crate::dialog::actions::apply_rule::{default_name, draft_targets, opened_targets, suggested_name};
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::rule_draft::RuleDraft;
use crate::dialog::spec::dialogue_flow::guided_finish::preview_id;
use crate::dialog::spec::dialogue_flow::{ask, is_guided};
use crate::dialog::spec;
use crate::seal_gate::load_rules;

/// What Continue reopens.
#[derive(Debug, Clone, PartialEq)]
pub enum Resume {
    /// The guided step that was open.
    Setup { node: String },
    /// The edit card of the rule with this name.
    Edit { name: String },
}

/// Guided nodes a vocabulary question leaves open that Continue can ask again.
fn resumable(node: &str) -> bool {
    is_guided(node) && !matches!(node, "ask_term" | "rule_applied")
}

/// The definition with a Continue chip when a setup or an edit is open: the chip is the question
/// the reply opens. With nothing open the definition comes back as it was.
pub fn offer(frame: &mut DialogueFrame, definition: String, input: &TurnIn) -> String {
    if let Some(mode) = frame.edit.clone() {
        let name = load_rules(input.rules_path)
            .ok()
            .and_then(|store| store.rules.into_iter().find(|rule| rule.id == mode.rule_id))
            .map_or_else(String::new, |rule| rule.name);
        frame.resume = Some(Resume::Edit { name });
        frame.next_open = Some("resume_edit".to_string());
        return definition;
    }
    let node = frame.next_open.clone().or_else(|| frame.open.clone());
    let draft_open = frame.draft.as_ref().is_some_and(|draft| !draft.is_applied());
    if let (Some(node), true) = (node, draft_open) {
        if resumable(&node) {
            frame.resume = Some(Resume::Setup { node });
            frame.next_open = Some("resume_setup".to_string());
        }
    }
    definition
}

/// The step `node` asked again, with the words its question needs.
fn reask(frame: &mut DialogueFrame, node: &str, draft: &RuleDraft, input: &TurnIn) -> String {
    match node {
        "ask_penalty" => ask(frame, node, &[("target", &opened_targets(draft))]),
        "ask_schedule" | "review_rule" => ask(frame, node, &[("target", &draft_targets(draft))]),
        "ask_rule_name" => {
            let (suggested, default) = (suggested_name(draft), default_name(&preview_id(input.rules_path)));
            ask(frame, node, &[("suggested", &suggested), ("default", &default)])
        }
        _ => ask(frame, node, &[]),
    }
}

/// Continue: the same step or the same edit card opens again. When the timer dropped it, nothing
/// opens and the reply says so.
pub fn answer(frame: &mut DialogueFrame, said: &str, input: &TurnIn) -> Option<String> {
    if !said.split(' ').any(|word| word == "continue") {
        return None;
    }
    let gone = |frame: &mut DialogueFrame| {
        frame.resume = None;
        frame.next_open = None;
        Some(spec::say("card.resume_gone", &[]))
    };
    match frame.resume.take() {
        Some(Resume::Setup { node }) => {
            let Some(draft) = frame.draft.clone().filter(|draft| !draft.is_applied()) else { return gone(frame) };
            Some(reask(frame, &node, &draft, input))
        }
        Some(Resume::Edit { .. }) => {
            let rule = frame
                .edit
                .as_ref()
                .and_then(|mode| load_rules(input.rules_path).ok().and_then(|store| store.rules.into_iter().find(|r| r.id == mode.rule_id)));
            let Some(rule) = rule else { return gone(frame) };
            staged_edits::open(frame, &rule, input.rules_path, &input.now);
            Some(ask(frame, "edit_card", &[]))
        }
        None => gone(frame),
    }
}
