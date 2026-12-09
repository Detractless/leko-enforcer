use std::io::Write;

use leko_core::domain::{allow_edit, direction_of, ChangeDirection, EditDecision, ProposedEdit, SealProof};
use leko_core::models::{QueuedEdit, Seal};
use leko_core::TechnologyManagementRule;

use crate::arguments::{CliArgs, EXIT_USAGE};
use crate::clock::CliClock;
use crate::commands::{emit_json, emit_text, load, refused, save, CommandResult};
use crate::services::output_json;

const USAGE: &str = "Usage: leko edit-rule|queue-edit --id ID --field FIELD --value JSON | delete-rule --id ID | cancel-edit --id ID [--store PATH] [--json]";

pub fn proof_of(args: &CliArgs) -> SealProof {
    SealProof {
        typing_ok: args.flags.contains_key("proof-typing"),
        task_ok: args.flags.contains_key("proof-task"),
        password_ok: args.flags.contains_key("proof-password"),
        verifier_satisfied: args.flags.contains_key("proof-verifier"),
        edit_window_ok: false,
    }
}

fn report(args: &CliArgs, message: &str, out: &mut dyn Write) -> CommandResult {
    if args.flags.contains_key("json") {
        emit_json(output_json::message(message), out)
    } else {
        emit_text(message, out)
    }
}

fn usage_error(problem: &str) -> (String, i32) {
    refused(format!("{} {}", problem, USAGE), EXIT_USAGE)
}

/// The rule as it would be after setting one field. It is validated only after the seal has
/// had its say, so a sealed rule answers with the seal even for an edit that would not validate.
fn edited(rule: &TechnologyManagementRule, field: &str, value: &str) -> Result<TechnologyManagementRule, (String, i32)> {
    let mut object = serde_json::to_value(rule).map_err(|error| refused(error.to_string(), 1))?;
    let parsed = serde_json::from_str::<serde_json::Value>(value)
        .unwrap_or_else(|_| serde_json::Value::String(value.to_string()));
    object[field] = parsed;
    serde_json::from_value(object).map_err(|error| refused(format!("Invalid edit: {}", error), 1))
}

pub fn run(args: &CliArgs, out: &mut dyn Write) -> CommandResult {
    if args.flags.contains_key("direction") {
        return Err(usage_error("The direction comes from the change itself, so --direction is not taken."));
    }
    if !crate::services::addon::check_pinned(args).map_err(|message| refused(message, 1))? {
        return Err(refused("the custom verifier was not satisfied", 1));
    }
    let id = args
        .flags
        .get("id")
        .ok_or_else(|| refused("The flag --id needs a value.", 2))?;
    let clock = CliClock::from_args(args).map_err(|error| refused(error, 1))?;
    let mut store = load(args)?;
    let index = store
        .rules
        .iter()
        .position(|rule| rule.id == *id)
        .ok_or_else(|| refused(format!("No rule has the id {}.", id), 1))?;

    if args.command == "cancel-edit" {
        if let Seal::QueuedDelaySeal { pending_edits, .. } = &mut store.rules[index].seal {
            for edit in pending_edits.iter_mut() {
                edit.cancelled = true;
            }
        } else {
            return Err(refused("The rule has no queued delay seal.", 1));
        }
        save(args, &store)?;
        return report(args, "Queued edit cancelled.", out);
    }

    let (field, value, updated, direction) = if args.command == "delete-rule" {
        let field = args.flags.get("field").cloned().unwrap_or_else(|| "rule".to_string());
        let value = args.flags.get("value").cloned().unwrap_or_else(|| "true".to_string());
        (field, value, None, ChangeDirection::Delete)
    } else {
        let field = args.flags.get("field").cloned().ok_or_else(|| usage_error("The flag --field needs a value."))?;
        let value = args.flags.get("value").cloned().ok_or_else(|| usage_error("The flag --value needs a value."))?;
        let updated = edited(&store.rules[index], &field, &value)?;
        let direction = direction_of(&store.rules[index], &updated);
        (field, value, Some(updated), direction)
    };
    let proposal = ProposedEdit { field: field.clone(), direction };
    let decision = allow_edit(&store.rules[index], &proposal, &clock.moment, &proof_of(args));
    if decision == EditDecision::Blocked {
        return Err(refused("The seal blocks this change.", 1));
    }
    if let Some(updated) = &updated {
        updated.validate().map_err(|error| refused(error.to_string(), 1))?;
    }
    match decision {
        EditDecision::Blocked => Err(refused("The seal blocks this change.", 1)),
        EditDecision::Queued => {
            if let Seal::QueuedDelaySeal { pending_edits, .. } = &mut store.rules[index].seal {
                pending_edits.push(QueuedEdit {
                    key: field,
                    value,
                    requested_at: clock.timestamp(),
                    cancelled: false,
                });
            } else {
                return Err(refused("The rule has no queued delay seal.", 1));
            }
            save(args, &store)?;
            report(args, "Edit queued.", out)
        }
        EditDecision::Allowed => match updated {
            None => {
                store.rules.remove(index);
                save(args, &store)?;
                report(args, "Rule deleted.", out)
            }
            Some(mut updated) => {
                let message = if direction == ChangeDirection::Pause {
                    updated.updated_at = clock.timestamp();
                    "Rule paused."
                } else {
                    "Rule edited."
                };
                store.rules[index] = updated;
                save(args, &store)?;
                report(args, message, out)
            }
        },
    }
}
