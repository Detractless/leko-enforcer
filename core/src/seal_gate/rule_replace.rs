//! Replaces a whole saved rule with an edited version of it, through the seal gate. The caller
//! holds the rules lock from reading the store until this returns.

use std::path::Path;

use crate::domain::dialogue_lookup as spec;
use crate::domain::{allow_edit, direction_of, EditDecision, ProofNow, ProposedEdit};
use crate::models::{QueuedEdit, Seal, TimeBasedSchedule};
use crate::store::atomic;
use crate::store::native_json::NativeStore;
use crate::TechnologyManagementRule;

use super::gated_change::unsaved_reply;
use super::unlock_start::passive;

/// What became of the edited rule. The texts are the reply to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Replaced {
    Saved,
    Unchanged,
    Queued(String),
    Refused(String),
    Failed(String),
}

/// The parts of a rule an edit may change, in the order they land. The seal comes last, because
/// landing a seal drops the edits that were waiting on the one before it.
const FIELDS: [&str; 7] = ["name", "target", "schedule", "penalty", "pass", "enabled", "seal"];

/// Replaces the rule at `index` with `wanted`. The id, the creation time and anything already
/// running (a Pomodoro session, an asked-for unlock, waiting edits) stay with the rule.
pub fn replace(
    store: &mut NativeStore,
    index: usize,
    wanted: TechnologyManagementRule,
    rules_path: &Path,
    at: &ProofNow,
) -> Replaced {
    let old = store.rules[index].clone();
    let mut new = keep_running(&old, wanted);
    if let Err(error) = new.validate() {
        return Replaced::Failed(error.to_string());
    }
    let before = store.clone();
    let stamp = at.moment.utc.to_rfc3339();
    let proposal = ProposedEdit { field: "rule".to_string(), direction: direction_of(&old, &new) };
    let result = match allow_edit(&old, &proposal, &at.moment, &passive(&old, rules_path, at)) {
        EditDecision::Blocked => return Replaced::Refused(changing("rules.seal_blocks", &old.name)),
        EditDecision::Queued if old.target.is_whole_device() != new.target.is_whole_device() => {
            // The target and the penalty can only change together here, and edits land one by one.
            return Replaced::Refused(changing("rules.seal_blocks", &old.name));
        }
        EditDecision::Queued => {
            queue_fields(&mut store.rules[index], &new, &stamp);
            Replaced::Queued(changing("rules.queued", &old.name))
        }
        EditDecision::Allowed => {
            drop_waiting(&mut new.seal);
            new.updated_at = old.updated_at.clone();
            if new == old {
                return Replaced::Unchanged;
            }
            new.updated_at = stamp;
            store.rules[index] = new;
            Replaced::Saved
        }
    };
    if *store != before && atomic::save_over(rules_path, &before, store).is_err() {
        *store = before;
        return Replaced::Failed(unsaved_reply());
    }
    result
}

fn changing(line: &str, name: &str) -> String {
    spec::say(line, &[("verb", &spec::say("rules.verbs.changing", &[])), ("name", name)])
}

/// `wanted` with the identity and running state of `old`. A session or an unlock carries over
/// only when its own settings are the same.
fn keep_running(old: &TechnologyManagementRule, mut wanted: TechnologyManagementRule) -> TechnologyManagementRule {
    wanted.id = old.id.clone();
    wanted.created_at = old.created_at.clone();
    if let TimeBasedSchedule::PomodoroSchedule { started_at, .. } = &old.schedule.time_based {
        let mut running = wanted.schedule.time_based.clone();
        if let TimeBasedSchedule::PomodoroSchedule { started_at: start, .. } = &mut running {
            *start = started_at.clone();
        }
        if running == old.schedule.time_based {
            wanted.schedule.time_based = running;
        }
    }
    if at_rest(&wanted.seal) == at_rest(&old.seal) {
        wanted.seal = old.seal.clone();
    }
    wanted
}

/// The seal's settings alone, without an asked-for unlock or waiting edits.
fn at_rest(seal: &Seal) -> Seal {
    match seal {
        Seal::CountdownSeal { wait_seconds, .. } => {
            Seal::CountdownSeal { wait_seconds: *wait_seconds, unseal_requested_at: None }
        }
        Seal::QueuedDelaySeal { delay_seconds, .. } => {
            Seal::QueuedDelaySeal { delay_seconds: *delay_seconds, pending_edits: Vec::new() }
        }
        other => other.clone(),
    }
}

/// The saved version is now the wanted one, so an edit still waiting for one of its parts must
/// not land over it later. A waiting delete is a separate request and stays.
fn drop_waiting(seal: &mut Seal) {
    if let Seal::QueuedDelaySeal { pending_edits, .. } = seal {
        pending_edits.iter_mut().filter(|edit| FIELDS.contains(&edit.key.as_str())).for_each(|edit| edit.cancelled = true);
    }
}

/// Queues one edit for each part that differs. The same edit already waiting keeps its place in
/// time, and an older one for the same part is cancelled.
fn queue_fields(rule: &mut TechnologyManagementRule, new: &TechnologyManagementRule, stamp: &str) {
    let (Ok(from), Ok(to)) = (serde_json::to_value(&*rule), serde_json::to_value(new)) else { return };
    let seal_changes = at_rest(&rule.seal) != at_rest(&new.seal);
    let Seal::QueuedDelaySeal { pending_edits, .. } = &mut rule.seal else { return };
    let mut added = false;
    for key in FIELDS {
        let changes = if key == "seal" { seal_changes } else { from[key] != to[key] };
        let value = to[key].to_string();
        let mut waiting = false;
        for edit in pending_edits.iter_mut().filter(|edit| edit.key == key && !edit.cancelled) {
            // A seal lands last, so it waits again behind anything just added.
            let same = changes && !waiting && edit.value == value && !(key == "seal" && added);
            waiting |= same;
            edit.cancelled = !same;
        }
        if changes && !waiting {
            pending_edits.push(QueuedEdit { key: key.to_string(), value, requested_at: stamp.to_string(), cancelled: false });
            added = true;
        }
    }
}
