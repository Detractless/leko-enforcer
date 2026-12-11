//! Add Pass after a rule is made: the pass kind question, then an Earn Pass on the new rule. The
//! save goes through core's seal check like any other loosening.

use leko_core::domain::{allow_edit, direction_of, EditDecision, ProposedEdit};
use leko_core::models::{Pass, PassCap, PassLength, PassRequirement, QueuedEdit, Seal};

use super::ladder::choose;
use super::{ask, miss};
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::undo_step::save_noted;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::spec;
use crate::seal_gate::{load_rules, unlock_start::passive};

/// The pass kind question, when `said` asks to add a pass.
pub fn offer(frame: &mut DialogueFrame, said: &str) -> Option<String> {
    said.split_whitespace().any(|word| word == "pass" || word == "passes").then(|| ask(frame, "ask_pass_kind", &[]))
}

fn requirement_of(rung: &str) -> Option<PassRequirement> {
    Some(match rung {
        "countdown_pass" => PassRequirement::CountdownPass { wait_seconds: 300 },
        "typing_pass" => PassRequirement::TypingPass,
        "physical_pass" => PassRequirement::PhysicalPass,
        "mental_pass" => PassRequirement::MentalPass,
        _ => return None,
    })
}

/// The answer to ask_pass_kind: an Earn Pass of that kind on the rule just made.
pub fn answer(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    let node = spec::node("ask_pass_kind")?;
    let Some(requirement) = choose(&node, "ask_pass_kind", input.text, 3).and_then(|rung| requirement_of(&rung)) else {
        return miss(frame, "ask_pass_kind", &[]);
    };
    frame.open = None;
    Some(save_pass(frame, requirement, input))
}

fn save_pass(frame: &mut DialogueFrame, requirement: PassRequirement, input: &TurnIn) -> String {
    let before = match load_rules(input.rules_path) {
        Ok(store) => store,
        Err(reply) => return reply,
    };
    let Some(index) = frame.last_rule_id.as_ref().and_then(|id| before.rules.iter().position(|rule| &rule.id == id)) else {
        return spec::say("rules.not_made", &[]);
    };
    let old = before.rules[index].clone();
    let mut new = old.clone();
    let kind = requirement.display_name();
    new.pass = Pass::EarnPass {
        requirement,
        length: PassLength::TimedPass { minutes: 15 },
        cap: PassCap::LimitedPasses { max_per_window: 3 },
    };
    if new.validate().is_err() {
        return spec::say("rules.not_made", &[]);
    }
    let proof = passive(&old, input.rules_path, &input.now);
    let proposal = ProposedEdit { field: "pass".to_string(), direction: direction_of(&old, &new) };
    let verb = spec::say("rules.verbs.adding_pass", &[]);
    let mut after = before.clone();
    match allow_edit(&old, &proposal, &input.now.moment, &proof) {
        EditDecision::Blocked => return spec::say("rules.seal_blocks", &[("verb", &verb), ("name", &old.name)]),
        EditDecision::Queued => match &mut after.rules[index].seal {
            Seal::QueuedDelaySeal { pending_edits, .. } => pending_edits.push(QueuedEdit {
                key: "pass".to_string(),
                value: serde_json::to_string(&new.pass).unwrap_or_default(),
                requested_at: input.now.moment.utc.to_rfc3339(),
                cancelled: false,
            }),
            _ => return spec::say("rules.seal_blocks", &[("verb", &verb), ("name", &old.name)]),
        },
        EditDecision::Allowed => {
            new.updated_at = input.now.moment.utc.to_rfc3339();
            after.rules[index] = new;
        }
    }
    if let Err(reply) = save_noted(frame, input.rules_path, &before, &after) {
        return reply;
    }
    if after.rules[index].pass == Pass::NoPass || after.rules[index].pass == old.pass {
        return spec::say("rules.queued", &[("verb", &verb), ("name", &old.name)]);
    }
    spec::say("pass.added", &[("kind", kind), ("name", &old.name)])
}
