use std::io::Write;

use leko_core::domain::seal_eval::with_hashed_password;
use leko_core::domain::{direction_of, ChangeDirection, EditDecision, ProposedEdit};
use leko_core::models::{QueuedEdit, Seal};
use leko_core::TechnologyManagementRule;

use crate::arguments::{CliArgs, EXIT_USAGE};
use crate::commands::proofs::{gather, ProofEnv};
use crate::commands::{emit_json, emit_text, load, refused, save, store_path, CommandResult};
use crate::services::output_json;

const USAGE: &str = "Usage: leko edit-rule|queue-edit --id ID --field FIELD --value JSON | delete-rule --id ID | cancel-edit --id ID [--rules-file PATH] [--json]";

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
    let mut updated: TechnologyManagementRule =
        serde_json::from_value(object).map_err(|error| refused(format!("Invalid edit: {}", error), 1))?;
    updated.seal = with_hashed_password(&updated.seal);
    Ok(updated)
}

/// Runs the command with proofs gathered through `env`: the real clock, stdin and stderr.
pub fn run_with(args: &CliArgs, out: &mut dyn Write, env: &mut ProofEnv) -> CommandResult {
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
    let before = load(args)?;
    let mut store = before.clone();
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
        save(args, &before, &store)?;
        return report(args, "Queued edit cancelled.", out);
    }

    let (field, value, mut updated, direction) = if args.command == "delete-rule" {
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
    let decided = gather::decide(&store.rules[index], &proposal, &store_path(args), env)?;
    let (decision, timestamp) = (decided.decision, decided.now.moment.utc.to_rfc3339());
    if decided.rehash {
        let rehashed = with_hashed_password(&store.rules[index].seal);
        store.rules[index].seal = rehashed;
        if args.command != "delete-rule" {
            updated = Some(edited(&store.rules[index], &field, &value)?);
        }
    }
    if decision == EditDecision::Blocked {
        if decided.rehash {
            save(args, &before, &store)?;
        }
        return Err(refused("The seal blocks this change. Nothing was changed.", 1));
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
                    requested_at: timestamp.clone(),
                    cancelled: false,
                });
            } else {
                return Err(refused("The rule has no queued delay seal.", 1));
            }
            save(args, &before, &store)?;
            report(args, "Edit queued.", out)
        }
        EditDecision::Allowed => match updated {
            None => {
                store.rules.remove(index);
                save(args, &before, &store)?;
                report(args, "Rule deleted.", out)
            }
            Some(mut updated) => {
                let message = if direction == ChangeDirection::Pause {
                    updated.updated_at = timestamp;
                    "Rule paused."
                } else {
                    "Rule edited."
                };
                store.rules[index] = updated;
                save(args, &before, &store)?;
                report(args, message, out)
            }
        },
    }
}

pub fn run(args: &CliArgs, out: &mut dyn Write, err: &mut dyn Write) -> CommandResult {
    crate::commands::proofs::with_real_env(err, |env| run_with(args, out, env))
}

const POMODORO_USAGE: &str = "Usage: leko start-pomodoro-schedule --id RULE [--rules-file PATH] [--json]";

/// `leko start-pomodoro --id RULE`: starts the rule's Pomodoro session now. Starting is a
/// tighten, so no seal is asked. A running session is left alone and exits 1.
pub fn start_pomodoro(args: &CliArgs, out: &mut dyn Write, env: &mut ProofEnv) -> CommandResult {
    use leko_core::domain::{pomodoro_phase_text, pomodoro_started_text, PomodoroStart};
    let unknown = args.flags.keys().any(|flag| !matches!(flag.as_str(), "id" | "rules-file" | "json"));
    let id = match args.flags.get("id") {
        Some(id) if !unknown && args.positional.is_empty() => id.clone(),
        _ => return Err(refused(format!("Name one rule with --id. {}", POMODORO_USAGE), EXIT_USAGE)),
    };
    let before = load(args)?;
    let mut store = before.clone();
    let index = store
        .rules
        .iter()
        .position(|rule| rule.id == id)
        .ok_or_else(|| refused(format!("No rule has the id {}.", id), 1))?;
    let now = env.now().moment;
    match leko_core::domain::start_pomodoro(&store.rules[index].schedule.time_based, &now) {
        PomodoroStart::NotPomodoro => Err(refused(format!("{id} doesn't have a Pomodoro schedule. Nothing changed."), 1)),
        PomodoroStart::AlreadyRunning(phase) => Err(refused(
            format!("A Pomodoro session is already running for {id}: {}. Nothing changed.", pomodoro_phase_text(&phase)),
            1,
        )),
        PomodoroStart::Started(schedule) => {
            let message = pomodoro_started_text(&id, &schedule);
            store.rules[index].schedule.time_based = schedule;
            store.rules[index].updated_at = now.utc.to_rfc3339();
            save(args, &before, &store)?;
            report(args, &message, out)
        }
    }
}
