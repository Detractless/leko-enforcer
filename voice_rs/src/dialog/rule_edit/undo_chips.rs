//! The chips under a finished change: Undo Edit, Undo Delete or Undo puts the last change back
//! exactly, Show Rules lists the rules again. It also routes the words of the edit card and the
//! Continue chip, so the one call in the turn steps covers every chip that is not a guided answer.

use serde_json::Value;

use super::resume_chip::{self, Resume};
use super::staged_edits;
use crate::dialog::spec;
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::{setup_answers, undo_step, DialogueFrame};
use crate::dialog::block_step::plain;
use crate::dialog::rule_form::card_payloads::outcome_card;

/// The nodes whose chips are an undo and Show Rules. They report a finished change and wait for no
/// answer.
pub const OUTCOME_NODES: [&str; 5] = ["outcome_edit", "outcome_delete", "outcome_cancel", "rule_applied", "quick_added"];

/// The answer to a chip of the open node, or None when the sentence is not one.
pub fn answer(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    let open = frame.open.clone()?;
    let said = plain(input.text);
    match open.as_str() {
        "edit_card" => staged_edits::answer(frame, &said, input),
        "resume_setup" | "resume_edit" => resume_chip::answer(frame, &said, input),
        node if OUTCOME_NODES.contains(&node) => outcome_chip(frame, &said, input),
        _ => None,
    }
}

/// Names the chips that carry a rule's name: the yes of the delete question reads "Delete NAME" and
/// is the primary chip, Continue editing names the rule and the name question's button shows the
/// numbered name. The pick still says what it did.
pub fn tune(footer: &mut Value, frame: &DialogueFrame) {
    let node = footer["node"].as_str().unwrap_or("").to_string();
    let held = frame.payload.as_ref();
    let delete_name = held.and_then(|p| p["delete_confirm"]["name"].as_str()).map(str::to_string);
    let resumed = match &frame.resume {
        Some(Resume::Edit { name }) if !name.is_empty() => Some(name.clone()),
        _ => None,
    };
    let Some(options) = footer["options"].as_array_mut() else { return };
    for option in options {
        match (node.as_str(), option["id"].as_str(), &delete_name, &resumed) {
            ("confirm_delete", Some("yes"), Some(name), _) => {
                option["says"] = option["label"].clone();
                option["label"] = Value::from(spec::say("card.delete_chip", &[("name", name)]));
                option["primary"] = Value::Bool(true);
            }
            ("resume_edit", Some("continue_edit"), _, Some(name)) => {
                option["says"] = option["label"].clone();
                option["label"] = Value::from(spec::say("card.continue_edit_chip", &[("name", name)]));
            }
            // No `says`: the button's own words name the default, which is choosing it.
            ("ask_rule_name", Some("use_default_name"), _, _) => {
                if let Some(default) = &frame.offered_name {
                    option["label"] = Value::from(spec::say("card.use_default_chip", &[("default", default)]));
                }
            }
            _ => {}
        }
    }
}

/// Undo or Show Rules after a finished change.
fn outcome_chip(frame: &mut DialogueFrame, said: &str, input: &TurnIn) -> Option<String> {
    match said {
        "undo" | "undo edit" | "undo delete" => {
            let text = undo_step::undo(frame, input.rules_path, &input.now);
            frame.payload = Some(outcome_card("check", &text));
            frame.next_open = None;
            Some(text)
        }
        "show rules" => Some(setup_answers::rule_list(frame, &input.snap())),
        _ => None,
    }
}
