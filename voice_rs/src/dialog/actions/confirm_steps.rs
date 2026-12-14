//! Seal and delete ask first and name what is at stake. Only a plain "yes" to the question runs
//! it: a seal is set on the rule the question named, and a delete goes through the seal gate, so
//! a rule that got sealed in between is still kept.

use std::path::Path;

use leko_core::domain::ProofNow;
use leko_core::models::Seal;
use serde_json::json;

use super::turn_off::{holds, sealed_reply};
use super::undo_step::save_noted;
use super::{rule_targets, DialogueFrame, PendingQuestion};
use crate::dialog::block_step::plain;
use crate::dialog::rule_form::{card_payloads, payload};
use crate::dialog::setup::rule_view::clock_time;
use crate::dialog::setup::{LiveSetupSnapshot, RuleView};
use crate::seal_gate::gated_change::{apply, Change};
use crate::seal_gate::unlock_start::passive;
use crate::dialog::spec::{self, dialogue_flow::ask};
use crate::seal_gate::load_rules;

const COUNTDOWN_SECONDS: u64 = 600;
/// Words a rule name made only of says nothing about which rule ("Block", "New rule").
const GENERIC: &[&str] = &["block", "blocks", "rule", "rules", "the", "my", "a", "new", "app", "site", "website"];

/// The rule the sentence names by its own name or by an app it blocks ("remove the Anki
/// block"). The longest name heard wins.
fn named_rule<'a>(text: &str, snap: &'a LiveSetupSnapshot) -> Option<&'a RuleView> {
    let padded = format!(" {} ", plain(text));
    let mut best: Option<(usize, &RuleView)> = None;
    for view in &snap.rules {
        let apps = view.apps.iter().filter_map(|id| snap.apps.iter().find(|a| &a.bundle_id == id)).map(|a| plain(&a.name));
        for name in std::iter::once(plain(&view.name)).chain(apps) {
            let specific = !name.is_empty() && name.split(' ').any(|w| !GENERIC.contains(&w));
            if specific && padded.contains(&format!(" {name} ")) && best.is_none_or(|(len, _)| name.len() > len) {
                best = Some((name.len(), view));
            }
        }
    }
    best.map(|(_, view)| view)
}

/// The rule a seal or delete is about: the first rule covering a named site, else the rule
/// named by its name or app, else the rule this thread touched last.
fn target_rule<'a>(frame: &DialogueFrame, text: &str, sites: &[String], snap: &'a LiveSetupSnapshot) -> Option<&'a RuleView> {
    if let Some(site) = sites.first() {
        let host = super::turn_off::host_of(site);
        let covering = snap.covering(host);
        return covering.iter().find(|v| v.enabled).or(covering.first()).copied();
    }
    named_rule(text, snap).or_else(|| snap.rule(frame.last_rule_id.as_deref()?))
}

fn one_time_end(rule: &leko_core::TechnologyManagementRule) -> Option<chrono::DateTime<chrono::Utc>> {
    let leko_core::models::TimeBasedSchedule::OneTimeSchedule { end_at, .. } = &rule.schedule.time_based else {
        return None;
    };
    chrono::DateTime::parse_from_rfc3339(end_at).ok().map(|t| t.with_timezone(&chrono::Utc))
}

/// "Seal that": asks first, naming how long the seal holds.
pub fn ask_seal(frame: &mut DialogueFrame, text: &str, sites: &[String], snap: &LiveSetupSnapshot, now: &ProofNow) -> String {
    if snap.unreadable {
        return spec::say("errors.unreadable", &[]);
    }
    let Some(view) = target_rule(frame, text, sites, snap) else {
        return spec::say("seal.nothing_to_seal", &[]);
    };
    if view.rule.seal != Seal::NoSeal {
        return spec::say("seal.already_sealed", &[("name", &view.name)]);
    }
    let target = rule_targets(view, snap);
    let (seal, question) = match view.ends_at.filter(|end| *end > now.moment.utc) {
        Some(end) => (
            Seal::ActiveScheduleSeal { buffer_minutes: 0 },
            ask(frame, "confirm_seal_until", &[("target", &target), ("time", &clock_time(end, now))]),
        ),
        None => (
            Seal::CountdownSeal { wait_seconds: COUNTDOWN_SECONDS, unseal_requested_at: None },
            ask(frame, "confirm_seal_countdown", &[("target", &target)]),
        ),
    };
    frame.pending_question = Some(PendingQuestion::Seal { rule_id: view.id.clone(), seal });
    question
}

/// "Delete the YouTube rule": asks first, naming what opens again. A sealed rule is kept.
pub fn ask_delete(frame: &mut DialogueFrame, text: &str, sites: &[String], snap: &LiveSetupSnapshot, now: &ProofNow) -> String {
    if snap.unreadable {
        return spec::say("errors.unreadable", &[]);
    }
    let Some(view) = target_rule(frame, text, sites, snap) else {
        return spec::say("rules.nothing_to_delete", &[]);
    };
    if holds(view) {
        return sealed_reply(view, "seal.outcome_kept", now);
    }
    let target = rule_targets(view, snap);
    frame.pending_question = Some(PendingQuestion::Delete { rule_id: view.id.clone() });
    let (words, schedule) = (payload::target_words(&view.rule.target), payload::schedule_words(&view.rule));
    frame.payload = Some(json!({
        "delete_confirm": { "name": view.name, "target": words, "schedule": schedule },
        "settle": card_payloads::delete_settle(&view.name),
    }));
    ask(frame, "confirm_delete", &[("target", &target)])
}

/// "Delete all rules": names every rule without a seal on it and asks once. Sealed rules stay.
pub fn ask_delete_all(frame: &mut DialogueFrame, snap: &LiveSetupSnapshot) -> String {
    if snap.unreadable {
        return spec::say("errors.unreadable", &[]);
    }
    let open: Vec<&RuleView> = snap.rules.iter().filter(|view| !holds(view)).collect();
    if open.is_empty() {
        return spec::say("rules.nothing_to_delete", &[]);
    }
    let names: Vec<String> = open.iter().map(|view| view.name.clone()).collect();
    frame.pending_question = Some(PendingQuestion::DeleteAll { rule_ids: open.iter().map(|view| view.id.clone()).collect() });
    ask(frame, "confirm_delete_all", &[("names", &super::joined(&names))])
}

/// The "yes" to delete all: each rule through the seal gate, saved once so one undo brings all back.
pub fn delete_all_now(frame: &mut DialogueFrame, rule_ids: &[String], rules_path: &Path, now: &ProofNow) -> String {
    let before = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return reply,
    };
    let mut after = before.clone();
    let (mut said, mut gone) = (Vec::new(), Vec::new());
    for id in rule_ids {
        let Some(index) = after.rules.iter().position(|r| &r.id == id) else { continue };
        let proof = passive(&after.rules[index], rules_path, now);
        let (reply, changed) = apply(&mut after, index, Change::Delete, &now.moment, &proof);
        said.push(reply);
        if changed {
            gone.push(id);
        }
    }
    if gone.is_empty() {
        return said.first().cloned().unwrap_or_else(|| spec::say("errors.gone", &[]));
    }
    if let Err(failed) = save_noted(frame, rules_path, &before, &after) {
        return failed;
    }
    gone.into_iter().for_each(|id| frame.forget_rule(id));
    said.join(" ")
}

/// The "yes" to a seal question.
pub fn seal_now(frame: &mut DialogueFrame, rule_id: &str, seal: Seal, rules_path: &Path, now: &ProofNow) -> String {
    let before = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return reply,
    };
    let mut after = before.clone();
    let Some(rule) = after.rules.iter_mut().find(|r| r.id == rule_id) else {
        return spec::say("errors.gone", &[]);
    };
    if rule.seal != Seal::NoSeal {
        return spec::say("seal.already_sealed", &[("name", &rule.name)]);
    }
    let reply = match &seal {
        Seal::ActiveScheduleSeal { .. } => match one_time_end(rule) {
            Some(end) => spec::say("seal.sealed_until", &[("name", &rule.name), ("time", &clock_time(end, now))]),
            None => spec::say("seal.sealed_until_end", &[("name", &rule.name)]),
        },
        _ => spec::say("seal.sealed_countdown", &[("name", &rule.name)]),
    };
    rule.seal = seal;
    rule.updated_at = now.moment.utc.to_rfc3339();
    if rule.validate().is_err() {
        return spec::say("seal.seal_failed", &[]);
    }
    if let Err(failed) = save_noted(frame, rules_path, &before, &after) {
        return failed;
    }
    frame.last_rule_id = Some(rule_id.to_string());
    reply
}

/// The "yes" to a delete question, through the seal gate.
pub fn delete_now(frame: &mut DialogueFrame, rule_id: &str, snap: &LiveSetupSnapshot, rules_path: &Path, now: &ProofNow) -> String {
    let before = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return reply,
    };
    let mut after = before.clone();
    let Some(index) = after.rules.iter().position(|r| r.id == rule_id) else {
        return spec::say("errors.gone", &[]);
    };
    let name = after.rules[index].name.clone();
    let proof = passive(&after.rules[index], rules_path, now);
    let (reply, changed) = apply(&mut after, index, Change::Delete, &now.moment, &proof);
    if !changed {
        return snap.rule(rule_id).map_or(reply, |view| sealed_reply(view, "seal.outcome_kept", now));
    }
    if let Err(failed) = save_noted(frame, rules_path, &before, &after) {
        return failed;
    }
    frame.forget_rule(rule_id);
    let text = spec::say("outcome.removed", &[("name", &name)]);
    frame.payload = Some(card_payloads::outcome_card("trash", &text));
    frame.next_open = Some("outcome_delete".to_string());
    text
}
