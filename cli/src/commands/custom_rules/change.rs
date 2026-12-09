//! `leko toggle-custom-rule` and `leko remove-custom-rule`. Turning a rule on happens at once;
//! turning it off and removing it go only through core's allow_edit, the same seal check
//! `edit-rule` uses. The direction comes from the command, never from a flag.

use std::io::Write;

use leko_core::domain::{allow_edit, ChangeDirection, EditDecision, ProposedEdit};
use leko_core::models::{QueuedEdit, Seal};
use leko_core::store::NativeStore;

use crate::arguments::{CliArgs, EXIT_REFUSED};
use crate::clock::CliClock;
use crate::commands::custom_rules::{check_flags, find_custom, id_flag, load, reply, rules_path, save};
use crate::commands::edit_rule::proof_of;
use crate::commands::{refused, CommandResult};

/// A weakening change and what to queue for it when a delay seal holds it back.
struct Weakening {
    direction: ChangeDirection,
    field: &'static str,
    queued_value: &'static str,
}

const TURN_OFF: Weakening = Weakening { direction: ChangeDirection::Pause, field: "enabled", queued_value: "false" };
const REMOVE: Weakening = Weakening { direction: ChangeDirection::Delete, field: "rule", queued_value: "delete" };

pub fn run(args: &CliArgs, out: &mut dyn Write) -> CommandResult {
    check_flags(args, &["id"], true)?;
    let id = id_flag(args)?;
    let clock = CliClock::from_args(args).map_err(|error| refused(error, EXIT_REFUSED))?;
    let path = rules_path(args);
    let mut store = load(&path)?;
    let index = find_custom(&store, &id)?;

    if args.command == "toggle-custom-rule" && !store.rules[index].enabled {
        store.rules[index].enabled = true;
        store.rules[index].updated_at = clock.timestamp();
        save(&path, &store)?;
        return reply(args, &format!("Turned on custom rule {}.", id), out);
    }
    let change = if args.command == "toggle-custom-rule" { TURN_OFF } else { REMOVE };

    if !crate::services::addon::check_pinned(args).map_err(|message| refused(message, EXIT_REFUSED))? {
        return Err(refused("the custom verifier was not satisfied", EXIT_REFUSED));
    }
    let proposal = ProposedEdit { field: change.field.to_string(), direction: change.direction };
    match allow_edit(&store.rules[index], &proposal, &clock.moment, &proof_of(args)) {
        EditDecision::Blocked => Err(refused("The seal blocks this change.", EXIT_REFUSED)),
        EditDecision::Queued => {
            queue(&mut store, index, &change, clock.timestamp())?;
            save(&path, &store)?;
            reply(args, &format!("Edit queued: {} changes when its delay seal ends.", id), out)
        }
        EditDecision::Allowed => {
            let message = if change.field == "rule" {
                store.rules.remove(index);
                format!("Removed custom rule {}.", id)
            } else {
                store.rules[index].enabled = false;
                store.rules[index].updated_at = clock.timestamp();
                format!("Turned off custom rule {}.", id)
            };
            save(&path, &store)?;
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
