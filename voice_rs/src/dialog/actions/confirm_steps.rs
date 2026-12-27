//! Seal and delete ask first and name what is at stake. Only a plain "yes" to the question runs
//! it: a seal is set on the rule the question named, and a delete goes through the seal gate, so
//! a rule that got sealed in between is still kept.

use std::path::Path;

use leko_core::domain::ProofNow;
use leko_core::models::Seal;
use serde_json::json;

use super::turn_off::{holds, sealed_reply};
use super::undo_step::save_noted;
use super::{rule_targets, short_targets, DialogueFrame, PendingQuestion, SealDuration};
use super::turn_steps::TurnIn;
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
pub(super) const GENERIC: &[&str] = &["block", "blocks", "rule", "rules", "the", "my", "a", "new", "app", "site", "website"];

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
    let time = view.ends_at.filter(|end| *end > now.moment.utc).map(|end| clock_time(end, now));
    let (seal, node, row) = match &time {
        Some(time) => (Seal::ActiveScheduleSeal { buffer_minutes: 0 }, "confirm_seal_until", spec::say("card.seal_until_row", &[("time", time)])),
        None => (
            Seal::CountdownSeal { wait_seconds: COUNTDOWN_SECONDS, unseal_requested_at: None },
            "confirm_seal_countdown",
            spec::say("card.seal_countdown_row", &[]),
        ),
    };
    frame.pending_question = Some(PendingQuestion::Seal { rule_id: view.id.clone(), seal });
    // The card shows the rule and the seal, and holds the Cancel and Seal buttons.
    frame.payload = Some(card_payloads::seal_confirm(node, &view.name, &payload::target_words(&view.rule.target), &row));
    ask(frame, node, &[("target", &target), ("time", time.as_deref().unwrap_or(""))])
}

/// Start a seal choice bound to the rule that was just saved.
pub fn after_setup_seal(frame: &mut DialogueFrame, input: &TurnIn) -> String {
    let snap = input.snap();
    if snap.unreadable {
        return spec::say("errors.unreadable", &[]);
    }
    let Some(view) = frame.last_rule_id.as_deref().and_then(|id| snap.rule(id)) else {
        return spec::say("seal.nothing_to_seal", &[]);
    };
    if view.rule.seal != Seal::NoSeal {
        return spec::say("seal.already_sealed", &[("name", &view.name)]);
    }
    ask_seal_selection(frame, &view.id, None, view.ends_at.is_some_and(|end| end > input.now.moment.utc))
}

fn ask_seal_selection(frame: &mut DialogueFrame, rule_id: &str, duration: Option<SealDuration>, active: bool) -> String {
    let key = match duration {
        Some(SealDuration::Countdown) => "seal.choose_countdown_duration",
        Some(SealDuration::Delay) => "seal.choose_delay_duration",
        None if active => "seal.choose_kind_active",
        None => "seal.choose_kind",
    };
    frame.pending_question = Some(PendingQuestion::SelectSeal { rule_id: rule_id.to_owned(), duration });
    ask(frame, "rule_applied", &[]);
    spec::say(key, &[])
}

/// True when `said` holds only the seal choice's own words: a kind, a number and a unit.
pub fn seal_words_only(said: &str) -> bool {
    !said.is_empty() && said.split_whitespace().all(|word| {
        matches!(word, "countdown" | "queued" | "delay" | "seal" | "for" | "a" | "an" | "and" | "half" | "active" | "schedule")
            || word.parse::<u32>().is_ok()
            || crate::dialog::spoken_length::small_number(word).is_some()
            || crate::dialog::spoken_length::unit_minutes(word).is_some()
    })
}

pub fn answer_seal_selection(frame: &mut DialogueFrame, question: PendingQuestion, input: &TurnIn) -> String {
    let PendingQuestion::SelectSeal { rule_id, duration } = question else { unreachable!() };
    let snap = input.snap();
    if snap.unreadable {
        return spec::say("errors.unreadable", &[]);
    }
    let Some(view) = snap.rule(&rule_id) else { return spec::say("errors.gone", &[]) };
    if view.rule.seal != Seal::NoSeal {
        return spec::say("seal.already_sealed", &[("name", &view.name)]);
    }
    let said = plain(input.text);
    if crate::dialog::block_step::is_no(&said) {
        frame.cancel_waiting();
        return spec::say("general.cancel", &[]);
    }
    let active = view.ends_at.is_some_and(|end| end > input.now.moment.utc);
    if active && matches!(said.as_str(), "active schedule" | "active schedule seal") {
        return seal_now(frame, &rule_id, Seal::ActiveScheduleSeal { buffer_minutes: 0 }, input.rules_path, &input.now);
    }
    let named = said.split_whitespace().filter_map(|word| match word {
        "countdown" => Some(SealDuration::Countdown),
        "delay" => Some(SealDuration::Delay),
        _ => None,
    }).collect::<Vec<_>>();
    if named.windows(2).any(|pair| pair[0] != pair[1]) {
        return ask_seal_selection(frame, &rule_id, None, active);
    }
    if !seal_words_only(&said) || input.text.split_whitespace().any(|word| word.starts_with(['-', '−'])) {
        return ask_seal_selection(frame, &rule_id, duration, active);
    }
    let duration = named.first().copied().or(duration);
    let crate::dialog::spoken_length::Length::Minutes(minutes) = crate::dialog::spoken_length::parse_length(input.text)
        else { return ask_seal_selection(frame, &rule_id, duration, active) };
    let seconds = u64::from(minutes) * 60;
    let seal = match duration {
        Some(SealDuration::Countdown) => Seal::CountdownSeal { wait_seconds: seconds, unseal_requested_at: None },
        Some(SealDuration::Delay) => Seal::QueuedDelaySeal { delay_seconds: seconds, pending_edits: Vec::new() },
        None => return ask_seal_selection(frame, &rule_id, None, active),
    };
    seal_now(frame, &rule_id, seal, input.rules_path, &input.now)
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
    let target = short_targets(view, snap);
    frame.pending_question = Some(PendingQuestion::Delete { rule_id: view.id.clone() });
    let (words, schedule) = (payload::target_words(&view.rule.target), payload::schedule_words(&view.rule));
    frame.payload = Some(json!({
        "delete_confirm": payload::target_entries(json!({ "name": view.name, "target": words, "schedule": schedule }), &view.rule.target),
        "settle": card_payloads::delete_settle(&view.name),
    }));
    ask(frame, "confirm_delete", &[("target", &target)])
}

/// "Delete all rules": names every rule without a seal on it and asks once. Sealed rules stay.
/// With `only`, the same for just the rules picked ("delete the first two").
pub fn ask_delete_all(frame: &mut DialogueFrame, snap: &LiveSetupSnapshot, only: Option<&[String]>) -> String {
    if snap.unreadable {
        return spec::say("errors.unreadable", &[]);
    }
    let meant = |view: &&RuleView| only.is_none_or(|ids| ids.contains(&view.id));
    let open: Vec<&RuleView> = snap.rules.iter().filter(meant).filter(|view| !holds(view)).collect();
    let sealed: Vec<String> = snap.rules.iter().filter(meant).filter(|view| holds(view)).map(|view| view.name.clone()).collect();
    let kept = (!sealed.is_empty()).then(|| spec::say("rules.seal_blocks", &[
        ("verb", &spec::say("rules.verbs.deleting", &[])), ("name", &super::joined(&sealed)),
    ]));
    if open.is_empty() {
        return kept.unwrap_or_else(|| spec::say("rules.nothing_to_delete", &[]));
    }
    let names: Vec<String> = open.iter().map(|view| view.name.clone()).collect();
    frame.pending_question = Some(PendingQuestion::DeleteAll { rule_ids: open.iter().map(|view| view.id.clone()).collect() });
    let node = if only.is_some() { "confirm_delete_picked" } else { "confirm_delete_all" };
    // The card lists the rules and holds the Cancel and Delete buttons.
    let rows: Vec<(String, String, String)> =
        open.iter().map(|view| (view.name.clone(), payload::target_words(&view.rule.target), payload::schedule_words(&view.rule))).collect();
    frame.payload = Some(card_payloads::delete_many(node, &rows));
    // Five rules or more: "delete every rule" gives their count, so the question stays short.
    let said = if only.is_none() && names.len() > card_payloads::DELETE_LINES {
        spec::say("rules.these_rules", &[("n", &names.len().to_string())])
    } else {
        super::joined(&names)
    };
    let question = ask(frame, node, &[("names", &said)]);
    match kept {
        // A reply is two sentences at most: with a sealed rule kept, the card names what goes.
        Some(kept) if only.is_none() => format!("{} {kept}", spec::say("rules.delete_all_short", &[])),
        Some(kept) => format!("{question} {kept}"),
        None => question,
    }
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
        Seal::CountdownSeal { wait_seconds, .. } if *wait_seconds != COUNTDOWN_SECONDS => {
            let length = crate::dialog::spoken_length::say_minutes((*wait_seconds / 60) as u32);
            spec::say("seal.sealed_countdown_duration", &[("name", &rule.name), ("length", &length)])
        }
        Seal::QueuedDelaySeal { delay_seconds, .. } => {
            let length = crate::dialog::spoken_length::say_minutes((*delay_seconds / 60) as u32);
            spec::say("seal.sealed_delay_duration", &[("name", &rule.name), ("length", &length)])
        }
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
