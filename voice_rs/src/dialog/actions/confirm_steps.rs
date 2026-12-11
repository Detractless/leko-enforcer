//! Seal and delete ask first and name what is at stake. Only a plain "yes" to the question runs
//! it: a seal is set on the rule the question named, and a delete goes through the seal gate, so
//! a rule that got sealed in between is still kept.

use std::path::Path;

use leko_core::domain::ProofNow;
use leko_core::models::Seal;

use super::turn_off::{holds, sealed_reply};
use super::undo_step::save_noted;
use super::{capitalized, rule_targets, DialogueFrame, PendingQuestion};
use crate::dialog::setup::rule_view::clock_time;
use crate::dialog::setup::{LiveSetupSnapshot, RuleView};
use crate::seal_gate::gated_change::{apply, Change};
use crate::seal_gate::unlock_start::passive;
use crate::seal_gate::{load_rules, UNREADABLE};

pub const NOTHING_TO_SEAL: &str = "There's no rule to seal right now.";
pub const NOTHING_TO_DELETE: &str = "There's no rule to delete right now.";
pub const GONE: &str = "That rule is gone, so nothing changed.";
const COUNTDOWN_SECONDS: u64 = 600;

/// The rule a seal or delete is about: the first rule covering a named site, else the rule this
/// thread touched last.
fn target_rule<'a>(frame: &DialogueFrame, sites: &[String], snap: &'a LiveSetupSnapshot) -> Option<&'a RuleView> {
    if let Some(site) = sites.first() {
        let host = super::turn_off::host_of(site);
        let covering = snap.covering(host);
        return covering.iter().find(|v| v.enabled).or(covering.first()).copied();
    }
    snap.rule(frame.last_rule_id.as_deref()?)
}

fn one_time_end(rule: &leko_core::TechnologyManagementRule) -> Option<chrono::DateTime<chrono::Utc>> {
    let leko_core::models::TimeBasedSchedule::OneTimeSchedule { end_at, .. } = &rule.schedule.time_based else {
        return None;
    };
    chrono::DateTime::parse_from_rfc3339(end_at).ok().map(|t| t.with_timezone(&chrono::Utc))
}

/// "Seal that": asks first, naming how long the seal holds.
pub fn ask_seal(frame: &mut DialogueFrame, sites: &[String], snap: &LiveSetupSnapshot, now: &ProofNow) -> String {
    if snap.unreadable {
        return UNREADABLE.to_string();
    }
    let Some(view) = target_rule(frame, sites, snap) else {
        return NOTHING_TO_SEAL.to_string();
    };
    if view.rule.seal != Seal::NoSeal {
        return format!("{} is already sealed, so I left its seal as it is.", view.name);
    }
    let target = rule_targets(view, snap);
    let (seal, question) = match view.ends_at.filter(|end| *end > now.moment.utc) {
        Some(end) => (
            Seal::ActiveScheduleSeal { buffer_minutes: 0 },
            format!("Seal the {target} block until {}? You won't be able to turn it off or delete it before then.", clock_time(end, now)),
        ),
        None => (
            Seal::CountdownSeal { wait_seconds: COUNTDOWN_SECONDS, unseal_requested_at: None },
            format!("Seal the {target} block with a 10 minute countdown seal? Turning it off would then take a 10 minute wait."),
        ),
    };
    frame.pending_question = Some(PendingQuestion::Seal { rule_id: view.id.clone(), seal });
    question
}

/// "Delete the YouTube rule": asks first, naming what opens again. A sealed rule is kept.
pub fn ask_delete(frame: &mut DialogueFrame, sites: &[String], snap: &LiveSetupSnapshot, now: &ProofNow) -> String {
    if snap.unreadable {
        return UNREADABLE.to_string();
    }
    let Some(view) = target_rule(frame, sites, snap) else {
        return NOTHING_TO_DELETE.to_string();
    };
    if holds(view) {
        return sealed_reply(view, "I kept it", now);
    }
    let target = rule_targets(view, snap);
    frame.pending_question = Some(PendingQuestion::Delete { rule_id: view.id.clone() });
    format!("Delete the {target} rule? {} will be open again right away.", capitalized(&target))
}

/// The "yes" to a seal question.
pub fn seal_now(frame: &mut DialogueFrame, rule_id: &str, seal: Seal, rules_path: &Path, now: &ProofNow) -> String {
    let before = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return reply.to_string(),
    };
    let mut after = before.clone();
    let Some(rule) = after.rules.iter_mut().find(|r| r.id == rule_id) else {
        return GONE.to_string();
    };
    if rule.seal != Seal::NoSeal {
        return format!("{} is already sealed, so I left its seal as it is.", rule.name);
    }
    let reply = match &seal {
        Seal::ActiveScheduleSeal { .. } => match one_time_end(rule) {
            Some(end) => format!("Sealed {} until {}.", rule.name, clock_time(end, now)),
            None => format!("Sealed {} until its schedule ends.", rule.name),
        },
        _ => format!("Sealed {} with a 10 minute countdown seal.", rule.name),
    };
    rule.seal = seal;
    rule.updated_at = now.moment.utc.to_rfc3339();
    if rule.validate().is_err() {
        return "I couldn't seal that rule, so nothing changed.".to_string();
    }
    if let Err(failed) = save_noted(frame, rules_path, &before, &after) {
        return failed.to_string();
    }
    frame.last_rule_id = Some(rule_id.to_string());
    reply
}

/// The "yes" to a delete question, through the seal gate.
pub fn delete_now(frame: &mut DialogueFrame, rule_id: &str, snap: &LiveSetupSnapshot, rules_path: &Path, now: &ProofNow) -> String {
    let before = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return reply.to_string(),
    };
    let mut after = before.clone();
    let Some(index) = after.rules.iter().position(|r| r.id == rule_id) else {
        return GONE.to_string();
    };
    let proof = passive(&after.rules[index], rules_path, now);
    let (reply, changed) = apply(&mut after, index, Change::Delete, &now.moment, &proof);
    if !changed {
        return snap.rule(rule_id).map_or(reply, |view| sealed_reply(view, "I kept it", now));
    }
    if let Err(failed) = save_noted(frame, rules_path, &before, &after) {
        return failed.to_string();
    }
    frame.forget_rule(rule_id);
    reply
}
