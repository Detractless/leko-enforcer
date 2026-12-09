//! Voice off, on, seal and delete, each sent through core's seal gate at the real time.

use leko_core::domain::{allow_edit, direction_of, ChangeDirection, EditDecision, ProposedEdit, SealProof};
use leko_core::models::{QueuedEdit, Seal};
use leko_core::store::native_json::NativeStore;
use leko_core::Moment;

/// What a spoken command asks of one rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    TurnOff,
    TurnOn,
    Seal,
    Delete,
}

/// The seal voice adds to an unsealed rule. Voice never replaces a seal that is already there.
const VOICE_SEAL_SECONDS: u64 = 300;

/// Applies `change` to the rule at `index` when its seal allows it with `proof` (a ready
/// countdown at most, since voice asks no challenge), queues it under a queued
/// delay seal, and otherwise leaves the store as it was. Returns the reply and whether the
/// store changed.
pub fn apply(store: &mut NativeStore, index: usize, change: Change, now: &Moment, proof: &SealProof) -> (String, bool) {
    let old = store.rules[index].clone();
    let name = old.name.clone();
    let mut new = old.clone();
    let (field, value, verb) = match change {
        Change::TurnOff if !old.enabled => return (format!("{name} is already off."), false),
        Change::TurnOn if old.enabled => return (format!("{name} is already on."), false),
        Change::Seal if old.seal != Seal::NoSeal => {
            return (format!("{name} is already sealed, so I left its seal as it is."), false)
        }
        Change::TurnOff => {
            new.enabled = false;
            ("enabled", "false".to_string(), "turning off")
        }
        Change::TurnOn => {
            new.enabled = true;
            ("enabled", "true".to_string(), "turning on")
        }
        Change::Seal => {
            new.seal = Seal::CountdownSeal { wait_seconds: VOICE_SEAL_SECONDS, unseal_requested_at: None };
            ("seal", serde_json::to_string(&new.seal).unwrap_or_default(), "sealing")
        }
        Change::Delete => ("rule", "true".to_string(), "deleting"),
    };
    let direction = match change {
        Change::Delete => ChangeDirection::Delete,
        _ => direction_of(&old, &new),
    };
    let proposal = ProposedEdit { field: field.to_string(), direction };
    match allow_edit(&old, &proposal, now, proof) {
        EditDecision::Blocked => (blocked(change, verb, &name), false),
        EditDecision::Queued => match &mut store.rules[index].seal {
            Seal::QueuedDelaySeal { pending_edits, .. } => {
                pending_edits.push(QueuedEdit {
                    key: field.to_string(),
                    value,
                    requested_at: now.utc.to_rfc3339(),
                    cancelled: false,
                });
                (format!("Queued {verb} {name}. It waits for the seal's delay."), true)
            }
            _ => (blocked(change, verb, &name), false),
        },
        EditDecision::Allowed if change == Change::Delete => {
            store.rules.remove(index);
            (format!("Removed {name}."), true)
        }
        EditDecision::Allowed => {
            new.updated_at = now.utc.to_rfc3339();
            store.rules[index] = new;
            let reply = match change {
                Change::TurnOff => format!("{name} is now off."),
                Change::TurnOn => format!("{name} is now on."),
                _ => format!("Sealed {name} with a 5-minute countdown."),
            };
            (reply, true)
        }
    }
}

fn blocked(change: Change, verb: &str, name: &str) -> String {
    if change == Change::Delete {
        format!("No matching unsealed rule was deleted: the seal blocks deleting {name}.")
    } else {
        format!("The seal blocks {verb} {name}.")
    }
}
