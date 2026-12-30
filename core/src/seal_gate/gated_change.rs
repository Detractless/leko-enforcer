//! Off, on, seal and delete, each sent through the seal gate at the real time, with the reading
//! and saving of the rules file around them.

use std::path::Path;

use crate::domain::dialogue_lookup as spec;
use crate::domain::{allow_edit, direction_of, ChangeDirection, EditDecision, ProofNow, ProposedEdit, SealProof};
use crate::models::{QueuedEdit, Seal};
use crate::store::native_json::NativeStore;
use crate::store::{atomic, rules_migration};
use crate::Moment;

use super::unlock_start::passive;

/// Loads the rules file: a missing file is an empty store, an unreadable one is an error.
/// The error is the reply to show: the file exists but cannot be read, and is left as it is.
pub fn load_rules(rules_path: &Path) -> Result<NativeStore, String> {
    atomic::load(rules_path).map_err(|_| spec::say("errors.unreadable", &[]))
}

/// The next `rule-NNN` id from the saved counter, so a deleted number is never handed out
/// again. If the counter cannot be saved it falls back to the lowest number no rule holds.
pub fn next_rule_id(store: &NativeStore, rules_path: &Path) -> String {
    let taken: Vec<String> = store.rules.iter().map(|rule| rule.id.clone()).collect();
    rules_migration::allocate_rule_id(rules_path, &taken).unwrap_or_else(|_| {
        (1..).map(rules_migration::padded_id).find(|id| !taken.contains(id)).unwrap_or_default()
    })
}

/// The reply when the rules file cannot be saved.
pub fn unsaved_reply() -> String {
    spec::say("errors.unsaved", &[])
}

/// Sends `change` through the seal gate for each rule at these places and saves once if any changed.
pub fn gated(store: &mut NativeStore, named: &[usize], change: Change, rules_path: &Path, at: &ProofNow) -> String {
    let before = store.clone();
    let mut replies = Vec::new();
    let mut changed = false;
    for &index in named.iter().rev() {
        let proof = passive(&store.rules[index], rules_path, at);
        let (reply, did) = apply(store, index, change, &at.moment, &proof);
        replies.push(reply);
        changed |= did;
    }
    replies.reverse();
    if changed && atomic::save_over(rules_path, &before, store).is_err() {
        return unsaved_reply();
    }
    replies.join(" ")
}

/// What a command asks of one rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    TurnOff,
    TurnOn,
    Seal,
    Delete,
}

/// The seal voice adds to an unsealed rule: one 10 minute countdown, on every voice path. Voice
/// never replaces a seal that is already there.
pub const VOICE_SEAL_SECONDS: u64 = 600;

/// Applies `change` to the rule at `index` when its seal allows it with `proof` (a ready
/// countdown at most, since voice asks no challenge), queues it under a queued
/// delay seal, and otherwise leaves the store as it was. Returns the reply and whether the
/// store changed.
pub fn apply(store: &mut NativeStore, index: usize, change: Change, now: &Moment, proof: &SealProof) -> (String, bool) {
    let old = store.rules[index].clone();
    let name = old.name.clone();
    let mut new = old.clone();
    let (field, value, verb) = match change {
        Change::TurnOff if !old.enabled => return (spec::say("rules.is_already_off", &[("name", &name)]), false),
        Change::TurnOn if old.enabled => return (spec::say("rules.is_already_on", &[("name", &name)]), false),
        Change::Seal if old.seal != Seal::NoSeal => return (spec::say("seal.already_sealed", &[("name", &name)]), false),
        Change::TurnOff => {
            new.enabled = false;
            ("enabled", "false".to_string(), "rules.verbs.turning_off")
        }
        Change::TurnOn => {
            new.enabled = true;
            ("enabled", "true".to_string(), "rules.verbs.turning_on")
        }
        Change::Seal => {
            new.seal = Seal::CountdownSeal { wait_seconds: VOICE_SEAL_SECONDS, unseal_requested_at: None };
            ("seal", serde_json::to_string(&new.seal).unwrap_or_default(), "rules.verbs.sealing")
        }
        Change::Delete => ("rule", "true".to_string(), "rules.verbs.deleting"),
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
                (spec::say("rules.queued", &[("verb", &spec::say(verb, &[])), ("name", &name)]), true)
            }
            _ => (blocked(change, verb, &name), false),
        },
        EditDecision::Allowed if change == Change::Delete => {
            store.rules.remove(index);
            (spec::say("rules.removed", &[("name", &name)]), true)
        }
        EditDecision::Allowed => {
            new.updated_at = now.utc.to_rfc3339();
            store.rules[index] = new;
            let reply = match change {
                Change::TurnOff => spec::say("rules.is_now_off", &[("name", &name)]),
                Change::TurnOn => spec::say("rules.is_now_on", &[("name", &name)]),
                _ => spec::say("seal.sealed_countdown", &[("name", &name)]),
            };
            (reply, true)
        }
    }
}

/// The reply when the seal stops a change. `verb` is the key of the verb phrase.
fn blocked(change: Change, verb: &str, name: &str) -> String {
    if change == Change::Delete {
        spec::say("rules.delete_blocked", &[("name", name)])
    } else {
        spec::say("rules.seal_blocks", &[("verb", &spec::say(verb, &[])), ("name", name)])
    }
}
