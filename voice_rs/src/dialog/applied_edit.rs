//! A follow up on a block that was already applied in this thread. Every change goes through
//! `core::allow_edit` with its real direction: longer and more sites tighten, shorter and fewer
//! sites loosen, turning off pauses. Core reads any schedule change as a weakening, so the
//! direction is worked out here from the lengths and sites and is never assumed to be Tighten.

use std::path::Path;

use leko_core::domain::{allow_edit, ChangeDirection, EditDecision, ProofNow, ProposedEdit};
use leko_core::models::{QueuedEdit, Seal, Target, TimeBasedSchedule};
use leko_core::store::native_json::NativeStore;
use leko_core::{Moment, TechnologyManagementRule};

use super::rule_draft::{RuleDraft, Said};
use super::block_sites::say_sites;
use super::spec;
use super::spoken_length::{say_minutes, Length};
use crate::seal_gate::unlock_start::passive;
use crate::seal_gate::{load_rules, unsaved_reply};

/// `start` plus `minutes`, as RFC 3339. The step is built from two parsed times so this crate
/// needs no date library of its own.
pub(super) fn plus_minutes(start: &Moment, minutes: u32) -> Option<String> {
    let zero = Moment::parse("1970-01-01T00:00:00Z", start.zone).ok()?.utc;
    let one = Moment::parse("1970-01-01T00:01:00Z", start.zone).ok()?.utc;
    Some((start.utc + (one - zero) * i32::try_from(minutes).ok()?).to_rfc3339())
}

/// The sites, start and length in minutes of a timed site block.
fn timed_block(rule: &TechnologyManagementRule, zone_of: &Moment) -> Option<(Vec<String>, Moment, u32)> {
    let Target::SpecificWebsites { sites } = &rule.target else {
        return None;
    };
    let TimeBasedSchedule::OneTimeSchedule { start_at, end_at } = &rule.schedule.time_based else {
        return None;
    };
    let start = Moment::parse(start_at, zone_of.zone).ok()?;
    let end = Moment::parse(end_at, zone_of.zone).ok()?;
    let minutes = u32::try_from((end.utc.timestamp() - start.utc.timestamp()) / 60).ok()?;
    Some((sites.clone(), start, minutes))
}

/// The edit the sentence asks of the rule: the new rule, the direction and a name for the change.
fn proposal(old: &TechnologyManagementRule, said: &Said, at: &Moment) -> Option<(TechnologyManagementRule, ChangeDirection, &'static str)> {
    let (sites, start, minutes) = timed_block(old, at)?;
    let mut new = old.clone();
    let mut new_sites = sites.clone();
    if said.remove {
        new_sites.retain(|site| !said.sites.contains(site));
    } else {
        for site in &said.sites {
            if !new_sites.contains(site) {
                new_sites.push(site.clone());
            }
        }
    }
    let new_minutes = match said.length {
        Length::Minutes(value) => value,
        _ => minutes,
    };
    let fewer = sites.iter().any(|site| !new_sites.contains(site));
    let shorter = new_minutes < minutes;
    new.target = Target::SpecificWebsites { sites: new_sites.clone() };
    new.schedule.time_based = TimeBasedSchedule::OneTimeSchedule {
        start_at: start.utc.to_rfc3339(),
        end_at: plus_minutes(&start, new_minutes)?,
    };
    if said.off && old.enabled {
        new.enabled = false;
    }
    let (direction, verb) = if shorter {
        (ChangeDirection::Weaken, "rules.verbs.shortening")
    } else if fewer {
        (ChangeDirection::Weaken, "rules.verbs.removing_sites_from")
    } else if !new.enabled {
        (ChangeDirection::Pause, "rules.verbs.turning_off")
    } else {
        (ChangeDirection::Tighten, "rules.verbs.changing")
    };
    Some((new, direction, verb))
}

fn summary(rule: &TechnologyManagementRule, at: &Moment) -> String {
    match timed_block(rule, at) {
        Some((sites, _, minutes)) => {
            spec::say("edit.summary", &[("sites", &say_sites(&sites)), ("minutes", &say_minutes(minutes))])
        }
        None => rule.name.clone(),
    }
}

fn save(before: &NativeStore, store: &NativeStore, rules_path: &Path) -> Option<String> {
    leko_core::store::save_over(rules_path, before, store).err().map(|_| unsaved_reply())
}

/// What a follow up did: the reply, and whether the seal stopped the change.
pub struct EditResult {
    pub reply: String,
    pub sealed: bool,
}

impl EditResult {
    pub(super) fn said(reply: String) -> Self {
        EditResult { reply, sealed: false }
    }
}

/// Applies the sentence to the applied block through the edit gate and returns Maeve's reply.
/// The draft follows the rule only when the edit went through.
pub fn run(draft: &mut RuleDraft, said: &Said, rules_path: &Path, at: &ProofNow) -> EditResult {
    if said.length == Length::Unclear {
        return EditResult::said(spec::say("errors.ask_length_again", &[]));
    }
    let mut store = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return EditResult::said(reply),
    };
    let id = draft.applied_rule_id.clone().unwrap_or_default();
    let Some(index) = store.rules.iter().position(|rule| rule.id == id) else {
        *draft = RuleDraft::default();
        return EditResult::said(spec::say("edit.rule_gone", &[]));
    };
    let old = store.rules[index].clone();
    // A rule that is not a timed site block is edited by the universal editor.
    let Some((new, direction, verb)) = proposal(&old, said, &at.moment) else {
        return crate::dialog::rule_edit::edit_turn::spoken(&old.id, said, rules_path, at);
    };
    if new == old {
        return EditResult::said(spec::say("edit.nothing_changed", &[("summary", &summary(&old, &at.moment))]));
    }
    let field = if new.enabled != old.enabled { "enabled" } else if new.target != old.target { "target" } else { "schedule" };
    let change = Change { new, field, direction, verb, done: Done::Block };
    let committed = commit(&mut store, index, change, rules_path, at);
    if let Some(new) = &committed.landed {
        if let Some((sites, _, minutes)) = timed_block(new, &at.moment) {
            draft.sites = sites;
            draft.minutes = Some(minutes);
        }
    }
    committed.result
}

/// How the reply names a change that landed.
pub enum Done {
    /// "Done. Blocking YouTube for 1 hour." or "Done. X is now off."
    Block,
    /// "Done. <rule> now has a new <field>."
    Field,
    /// "Done. The rule is now called <name>."
    Rename,
    /// "Done. <rule> is on." or "Done. <rule> is now off."
    Toggle,
}

/// One edit of the rule at `index`: the rule as it should be, the field that changes, the direction
/// of the change and the dialogue key of the verb the seal replies use.
pub struct Change {
    pub new: TechnologyManagementRule,
    pub field: &'static str,
    pub direction: ChangeDirection,
    pub verb: &'static str,
    pub done: Done,
}

/// What `commit` did: the reply, and the rule as saved when the edit landed.
pub struct Committed {
    pub result: EditResult,
    pub landed: Option<TechnologyManagementRule>,
}

/// The one place an edit meets the edit gate: every edit, rename included, is judged by
/// `core::allow_edit` before it is saved or queued.
pub fn commit(store: &mut NativeStore, index: usize, change: Change, rules_path: &Path, at: &ProofNow) -> Committed {
    let before = store.clone();
    let old = store.rules[index].clone();
    let verb = spec::say(change.verb, &[]);
    let edit = ProposedEdit { field: change.field.to_string(), direction: change.direction };
    let proof = passive(&old, rules_path, at);
    let none = |result| Committed { result, landed: None };
    match allow_edit(&old, &edit, &at.moment, &proof) {
        EditDecision::Blocked => none(EditResult { reply: spec::say("rules.seal_blocks", &[("verb", &verb), ("name", &old.name)]), sealed: true }),
        EditDecision::Queued => {
            if let Seal::QueuedDelaySeal { pending_edits, .. } = &mut store.rules[index].seal {
                let value = queued_value(&change.new, change.field);
                pending_edits.push(QueuedEdit { key: change.field.to_string(), value, requested_at: at.moment.utc.to_rfc3339(), cancelled: false });
            }
            let queued = || spec::say("rules.queued", &[("verb", &verb), ("name", &old.name)]);
            none(EditResult::said(save(&before, store, rules_path).unwrap_or_else(queued)))
        }
        EditDecision::Allowed => {
            let mut new = change.new;
            new.updated_at = at.moment.utc.to_rfc3339();
            store.rules[index] = new.clone();
            if let Some(failed) = save(&before, store, rules_path) {
                store.rules[index] = old;
                return none(EditResult::said(failed));
            }
            let reply = match (change.done, new.enabled) {
                (Done::Block, true) => spec::say("edit.done_blocking", &[("summary", &summary(&new, &at.moment))]),
                (Done::Block | Done::Toggle, false) => spec::say("edit.done_off", &[("name", &old.name)]),
                (Done::Toggle, true) => spec::say("edit.done_toggle_on", &[("name", &new.name)]),
                (Done::Rename, _) => spec::say("edit.done_rename", &[("name", &new.name)]),
                (Done::Field, _) => spec::say("edit.done_field", &[("name", &new.name), ("field", change.field)]),
            };
            Committed { result: EditResult::said(reply), landed: Some(new) }
        }
    }
}

/// The text a queued edit keeps for the field it changes.
fn queued_value(new: &TechnologyManagementRule, field: &str) -> String {
    let json = match field {
        "name" => serde_json::to_string(&new.name),
        "schedule" => serde_json::to_string(&new.schedule),
        "penalty" => serde_json::to_string(&new.penalty),
        "enabled" => serde_json::to_string(&new.enabled),
        _ => serde_json::to_string(&new.target),
    };
    json.unwrap_or_default()
}
