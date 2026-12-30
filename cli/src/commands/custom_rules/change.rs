//! `leko toggle-custom-rule` and `leko remove-custom-rule`. Turning a rule on happens at once;
//! turning it off and removing it go only through core's allow_edit, the same seal check
//! `edit-rule` uses. The direction comes from the command, never from a flag.

use std::io::Write;

use leko_core::domain::seal_eval::with_hashed_password;
use leko_core::domain::{ChangeDirection, EditDecision, ProposedEdit};
use leko_core::models::{QueuedEdit, Seal};
use leko_core::store::NativeStore;

use crate::arguments::{CliArgs, EXIT_REFUSED};
use crate::commands::custom_rules::{check_flags, find_custom, id_flag, load, reply, rules_path, save};
use crate::commands::proofs::{gather, with_real_env, ProofEnv};
use crate::commands::{refused, CommandResult};

/// A weakening change and what to queue for it when a delay seal holds it back.
struct Weakening {
    direction: ChangeDirection,
    field: &'static str,
    queued_value: &'static str,
}

const TURN_OFF: Weakening = Weakening { direction: ChangeDirection::Pause, field: "enabled", queued_value: "false" };
const REMOVE: Weakening = Weakening { direction: ChangeDirection::Delete, field: "rule", queued_value: "delete" };

pub fn run(args: &CliArgs, out: &mut dyn Write, err: &mut dyn Write) -> CommandResult {
    with_real_env(err, |env| run_with(args, out, env))
}

/// Runs the command with proofs gathered through `env`: the real clock, stdin and stderr.
pub fn run_with(args: &CliArgs, out: &mut dyn Write, env: &mut ProofEnv) -> CommandResult {
    check_flags(args, &["id"], true)?;
    let id = id_flag(args)?;
    let path = rules_path(args);
    let before = load(&path)?;
    let mut store = before.clone();
    let index = find_custom(&store, &id)?;

    if args.command == "toggle-custom-website-rule" && !store.rules[index].enabled {
        store.rules[index].enabled = true;
        store.rules[index].updated_at = env.now().moment.utc.to_rfc3339();
        save(&path, &before, &store)?;
        return reply(args, &format!("Turned on custom rule {}.", id), out);
    }
    let change = if args.command == "toggle-custom-website-rule" { TURN_OFF } else { REMOVE };

    if !crate::services::addon::check_pinned(args).map_err(|message| refused(message, EXIT_REFUSED))? {
        return Err(refused("the custom verifier was not satisfied", EXIT_REFUSED));
    }
    let proposal = ProposedEdit { field: change.field.to_string(), direction: change.direction };
    let decided = gather::decide(&store.rules[index], &proposal, &path, env)?;
    let timestamp = decided.now.moment.utc.to_rfc3339();
    if decided.rehash {
        let rehashed = with_hashed_password(&store.rules[index].seal);
        store.rules[index].seal = rehashed;
    }
    match decided.decision {
        EditDecision::Blocked => {
            if decided.rehash {
                save(&path, &before, &store)?;
            }
            Err(refused("The seal blocks this change. Nothing was changed.", EXIT_REFUSED))
        }
        EditDecision::Queued => {
            queue(&mut store, index, &change, timestamp)?;
            save(&path, &before, &store)?;
            reply(args, &format!("Edit queued: {} changes when its delay seal ends.", id), out)
        }
        EditDecision::Allowed => {
            let message = if change.field == "rule" {
                store.rules.remove(index);
                format!("Removed custom rule {}.", id)
            } else {
                store.rules[index].enabled = false;
                store.rules[index].updated_at = timestamp;
                format!("Turned off custom rule {}.", id)
            };
            save(&path, &before, &store)?;
            reply(args, &message, out)
        }
    }
}

fn queue(store: &mut NativeStore, index: usize, change: &Weakening, requested_at: String) -> CommandResult {
    let Seal::QueuedDelaySeal { pending_edits, .. } = &mut store.rules[index].seal else {
        return Err(refused("The rule has no queued delay seal.", EXIT_REFUSED));
    };
    pending_edits.push(QueuedEdit {
        key: change.field.to_string(),
        value: change.queued_value.to_string(),
        requested_at,
        cancelled: false,
    });
    Ok(())
}
