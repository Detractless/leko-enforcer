//! A follow up on a block that was already applied in this thread. Every change goes through
//! `core::allow_edit` with its real direction: longer and more sites tighten, shorter and fewer
//! sites loosen, turning off pauses. Core reads any schedule change as a weakening, so the
//! direction is worked out here from the lengths and sites and is never assumed to be Tighten.

use std::path::Path;

use leko_core::domain::{allow_edit, ChangeDirection, EditDecision, ProofNow, ProposedEdit};
use leko_core::models::{QueuedEdit, Seal, Target, TimeBasedSchedule};
use leko_core::store::native_json::NativeStore;
use leko_core::{Moment, TechnologyManagementRule};

use super::block_draft::{BlockDraft, Said, ASK_LENGTH_AGAIN};
use super::block_sites::say_sites;
use super::spoken_length::{say_minutes, Length};
use crate::seal_gate::unlock_start::passive;
use crate::seal_gate::{load_rules, UNSAVED};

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
        (ChangeDirection::Weaken, "shortening")
    } else if fewer {
        (ChangeDirection::Weaken, "removing sites from")
    } else if !new.enabled {
        (ChangeDirection::Pause, "turning off")
    } else {
        (ChangeDirection::Tighten, "changing")
    };
    Some((new, direction, verb))
}

fn summary(rule: &TechnologyManagementRule, at: &Moment) -> String {
    match timed_block(rule, at) {
        Some((sites, _, minutes)) => format!("{} for {}", say_sites(&sites), say_minutes(minutes)),
        None => rule.name.clone(),
    }
}

fn save(store: &NativeStore, rules_path: &Path) -> Option<String> {
    leko_core::store::atomic::save(rules_path, store).err().map(|_| UNSAVED.to_string())
}

/// Applies the sentence to the applied block through the edit gate and returns Maeve's reply.
/// The draft follows the rule only when the edit went through.
pub fn run(draft: &mut BlockDraft, said: &Said, rules_path: &Path, at: &ProofNow) -> String {
    if said.length == Length::Unclear {
        return ASK_LENGTH_AGAIN.to_string();
    }
    let mut store = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return reply.to_string(),
    };
    let id = draft.applied_rule_id.clone().unwrap_or_default();
    let Some(index) = store.rules.iter().position(|rule| rule.id == id) else {
        *draft = BlockDraft::default();
        return "That block is gone, so nothing changed.".to_string();
    };
    let old = store.rules[index].clone();
    let Some((new, direction, verb)) = proposal(&old, said, &at.moment) else {
        return format!("I can only change timed site blocks, so I left {} as it is.", old.name);
    };
    if new == old {
        return format!("Nothing changed. {} stays as it is.", summary(&old, &at.moment));
    }
    let field = if new.enabled != old.enabled { "enabled" } else if new.target != old.target { "target" } else { "schedule" };
    let edit = ProposedEdit { field: field.to_string(), direction };
    let proof = passive(&old, rules_path, at);
    match allow_edit(&old, &edit, &at.moment, &proof) {
        EditDecision::Blocked => format!("The seal blocks {verb} {}, so nothing changed.", old.name),
        EditDecision::Queued => {
            if let Seal::QueuedDelaySeal { pending_edits, .. } = &mut store.rules[index].seal {
                let value = serde_json::to_string(&new.target).unwrap_or_default();
                pending_edits.push(QueuedEdit { key: field.to_string(), value, requested_at: at.moment.utc.to_rfc3339(), cancelled: false });
            }
            save(&store, rules_path).unwrap_or_else(|| format!("Queued {verb} {}. It waits for the seal's delay.", old.name))
        }
        EditDecision::Allowed => {
            let mut new = new;
            new.updated_at = at.moment.utc.to_rfc3339();
            store.rules[index] = new.clone();
            if let Some(failed) = save(&store, rules_path) {
                return failed;
            }
            if let Some((sites, _, minutes)) = timed_block(&new, &at.moment) {
                draft.sites = sites;
                draft.minutes = Some(minutes);
            }
            if new.enabled {
                format!("Done. Blocking {}.", summary(&new, &at.moment))
            } else {
                format!("Done. {} is now off.", old.name)
            }
        }
    }
}
