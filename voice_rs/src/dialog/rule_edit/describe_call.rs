//! The `describe_rule` tool: words a picked model wrote for a rule's description. The call only
//! puts them on the edit card, where they wait for the user's save. The check here keeps a model
//! from touching a description nobody asked about.

use super::description_edit::stage_from_model;
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::spec;
use crate::harness::model_reply::Call;
use crate::harness::talk_memory::words_of;
use crate::seal_gate::load_rules;

/// Why a description may not follow this message: the user did not ask to describe a rule.
pub fn unasked(calls: &[Call], message: &str) -> Option<String> {
    let asked = words_of(message).iter().any(|word| word.starts_with("descri"));
    let wrote = calls.iter().any(|call| matches!(call, Call::Describe { .. }));
    (wrote && !asked).then(|| "the user did not ask for a description, so change nothing about it".to_string())
}

/// Puts the model's words on the edit card of the rule. Nothing is written until the user saves.
pub fn stage(frame: &mut DialogueFrame, rule_id: &str, text: &str, input: &TurnIn) -> String {
    let rule = load_rules(input.rules_path).ok().and_then(|store| store.rules.into_iter().find(|rule| rule.id == rule_id));
    match rule {
        Some(rule) => stage_from_model(frame, &rule, text, input),
        None => spec::say("edit.rule_gone", &[]),
    }
}
