//! "Undo that": the rules the last change in this thread touched, before and after, put back
//! once. A rule that changed since (in the app, say) is left alone, and putting back a looser
//! form of a rule that is sealed now goes through the seal check like any other loosening.

use std::path::Path;

use leko_core::domain::{allow_edit, direction_of, ChangeDirection, EditDecision, ProofNow, ProposedEdit};
use leko_core::store::native_json::NativeStore;
use leko_core::TechnologyManagementRule as Rule;

use super::{joined, DialogueFrame};
use crate::dialog::setup::rule_view::{unlock_step, with_article};
use crate::dialog::setup::{snapshot, AppCatalog};
use crate::seal_gate::unlock_start::passive;
use crate::dialog::spec;
use crate::seal_gate::{load_rules, unsaved_reply};

/// One change: the rule id, its form before and its form after (None when it did not exist).
pub type RuleChange = (String, Option<Rule>, Option<Rule>);

#[derive(Debug, Clone, PartialEq)]
pub struct UndoStep {
    pub changes: Vec<RuleChange>,
    /// Where each removed rule stood in the list, so Undo puts it back at the same place.
    pub places: Vec<(String, usize)>,
}

/// The rules that differ between two stores, by id.
pub fn diff(before: &NativeStore, after: &NativeStore) -> UndoStep {
    let find = |store: &NativeStore, id: &str| store.rules.iter().find(|r| r.id == id).cloned();
    let mut ids: Vec<String> = before.rules.iter().map(|r| r.id.clone()).collect();
    ids.extend(after.rules.iter().map(|r| r.id.clone()).filter(|id| !before.rules.iter().any(|r| &r.id == id)));
    let changes = ids
        .into_iter()
        .map(|id| {
            let (old, new) = (find(before, &id), find(after, &id));
            (id, old, new)
        })
        .filter(|(_, old, new)| old != new)
        .collect();
    let places = before.rules.iter().enumerate().filter(|(_, r)| !after.rules.iter().any(|a| a.id == r.id)).map(|(i, r)| (r.id.clone(), i)).collect();
    UndoStep { changes, places }
}

/// Saves `after` through the atomic save and, once it is on disk, keeps the undo step.
pub fn save_noted(frame: &mut DialogueFrame, rules_path: &Path, before: &NativeStore, after: &NativeStore) -> Result<(), String> {
    leko_core::store::atomic::save(rules_path, after).map_err(|_| unsaved_reply())?;
    let step = diff(before, after);
    if !step.changes.is_empty() {
        frame.undo = Some(step);
    }
    Ok(())
}

fn field(current: &Rule, wanted: &Rule) -> &'static str {
    if current.seal != wanted.seal {
        "seal"
    } else if current.enabled != wanted.enabled {
        "enabled"
    } else if current.target != wanted.target {
        "target"
    } else {
        "schedule"
    }
}

/// The refusal for a rule whose seal blocks the undo.
fn refused(current: &Rule, rules_path: &Path, now: &ProofNow) -> String {
    let snap = snapshot(rules_path, &AppCatalog::default(), now);
    let step = snap.rule(&current.id).map_or_else(|| spec::say("unlock.step_fallback", &[]), |v| unlock_step(v, now));
    let kind = snap.rule(&current.id).map_or("seal", |v| v.seal_kind);
    spec::say("undo.refused", &[("name", &current.name), ("seal", &with_article(kind)), ("step", &step)])
}

/// Puts back the state from before the last change in this thread.
pub fn undo(frame: &mut DialogueFrame, rules_path: &Path, now: &ProofNow) -> String {
    let Some(step) = frame.undo.clone() else {
        return spec::say("undo.nothing", &[]);
    };
    let mut store = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return reply,
    };
    let (mut removed, mut restored) = (Vec::new(), Vec::new());
    for (id, old, new) in &step.changes {
        let at = store.rules.iter().position(|r| &r.id == id);
        let current = at.map(|i| store.rules[i].clone());
        if current != *new {
            frame.undo = None;
            return spec::say("undo.changed_since", &[]);
        }
        let (Some(at), Some(current)) = (at, current) else {
            if let Some(old) = old {
                restored.push(old.name.clone());
                let place = step.places.iter().find(|(place_id, _)| place_id == id).map_or(store.rules.len(), |(_, i)| (*i).min(store.rules.len()));
                store.rules.insert(place, old.clone());
            }
            continue;
        };
        let edit = match old {
            None => ProposedEdit { field: "rule".to_string(), direction: ChangeDirection::Delete },
            Some(old) => ProposedEdit { field: field(&current, old).to_string(), direction: direction_of(&current, old) },
        };
        if allow_edit(&current, &edit, &now.moment, &passive(&current, rules_path, now)) != EditDecision::Allowed {
            return refused(&current, rules_path, now);
        }
        match old {
            None => {
                removed.push(current.name.clone());
                store.rules.remove(at);
            }
            Some(old) => {
                restored.push(old.name.clone());
                store.rules[at] = old.clone();
            }
        }
    }
    if leko_core::store::atomic::save(rules_path, &store).is_err() {
        return unsaved_reply();
    }
    frame.undo = None;
    for (id, old, _) in &step.changes {
        if old.is_none() {
            frame.forget_rule(id);
        }
    }
    match (removed.is_empty(), restored.is_empty()) {
        (false, true) => spec::say("undo.done_removed", &[("names", &joined(&removed))]),
        (true, false) if restored.len() > 1 => spec::say("undo.done_restored_many", &[("names", &joined(&restored))]),
        (true, false) => spec::say("undo.done_restored", &[("names", &joined(&restored))]),
        _ => spec::say("undo.done_both", &[("removed", &joined(&removed)), ("restored", &joined(&restored))]),
    }
}
