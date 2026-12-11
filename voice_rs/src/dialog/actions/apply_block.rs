//! Turns a complete block draft into rules at once: one website rule for its sites and sections,
//! one app rule for its installed apps, each with a schedule that starts now. A new block only
//! adds limits, so it needs no seal check; the save goes through the store's atomic save.

use std::path::Path;

use chrono::{DateTime, Duration, Utc};
use leko_core::domain::{pack_rule, ProofNow};
use leko_core::models::{pack_rule_id, policy_pack, Pass, Penalty, Schedule, Seal, Target, TimeBasedSchedule, UsageLimit};
use leko_core::store::native_json::NativeStore;
use leko_core::TechnologyManagementRule as Rule;

use super::undo_step::save_noted;
use super::{joined, DialogueFrame};
use crate::dialog::block_draft::BlockDraft;
use crate::dialog::block_sites::say_sites;
use crate::dialog::slots::{say_span, Span};
use crate::dialog::spoken_length::say_minutes;
use crate::dialog::spec::{self, dialogue_flow::ask};
use crate::custom_rules::create_custom;
use crate::seal_gate::load_rules;

/// A free rule id in the `rule-N` style the other voice rules use.
pub fn free_id(store: &NativeStore) -> String {
    let mut number = store.rules.len() + 1;
    while store.rules.iter().any(|rule| rule.id == format!("rule-{number}")) {
        number += 1;
    }
    format!("rule-{number}")
}

/// The schedule for `span`, starting at `now`.
pub fn schedule_for(span: Span, now: &ProofNow) -> Option<TimeBasedSchedule> {
    let start = now.moment.utc;
    let end: DateTime<Utc> = match span {
        Span::Minutes(minutes) => start + Duration::minutes(i64::from(minutes)),
        Span::Until(at) => at,
        Span::AlwaysOn => return Some(TimeBasedSchedule::AlwaysOnSchedule),
        Span::Unclear | Span::Absent => return None,
    };
    Some(TimeBasedSchedule::OneTimeSchedule { start_at: start.to_rfc3339(), end_at: end.to_rfc3339() })
}

/// What the draft blocks, said the way the user said it.
pub fn draft_targets(draft: &BlockDraft) -> String {
    let mut items = Vec::new();
    if !draft.sites.is_empty() {
        items.push(say_sites(&draft.sites));
    }
    items.extend(draft.apps.iter().map(|app| spec::say("rules.phrase_app", &[("app", &app.name)])));
    for id in &draft.packs {
        let spoken = policy_pack(id).map_or(id.as_str(), |pack| pack.spoken);
        items.push(spec::say("packs.phrase_pack", &[("pack", spoken)]));
    }
    items.extend(draft.topics.iter().map(|topic| spec::say("rules.phrase_custom", &[("topic", topic)])));
    items.extend(draft.device.map(|action| action.display_name().to_string()));
    joined(&items)
}

/// The next question for a draft that is not complete: the schedule when a target is known,
/// else the website question.
pub fn ask_missing(frame: &mut DialogueFrame, draft: &BlockDraft) -> String {
    if draft.has_target() {
        ask(frame, "ask_schedule", &[("target", &draft_targets(draft))])
    } else {
        ask(frame, "pick_site", &[])
    }
}

/// The schedule a draft asks for: Pomodoro, else its length starting at `now`.
fn draft_schedule(draft: &BlockDraft, now: &ProofNow) -> Option<TimeBasedSchedule> {
    if let Some((days, window)) = &draft.routine {
        return Some(TimeBasedSchedule::RoutineSchedule { days: days.clone(), windows: vec![window.clone()] });
    }
    if draft.usage.is_some() {
        return Some(TimeBasedSchedule::AlwaysOnSchedule);
    }
    if draft.pomodoro {
        return Some(TimeBasedSchedule::PomodoroSchedule {
            work_minutes: 25,
            break_minutes: 5,
            cycles: 4,
            started_at: Some(now.moment.utc.to_rfc3339()),
        });
    }
    schedule_for(draft.span(), now)
}

/// Adds the draft's policy pack and custom topic rules, each on `time_based`. A pack that already
/// has an unsealed rule is switched on with the new schedule; a sealed one is left alone.
fn add_pack_and_topic_rules(after: &mut NativeStore, draft: &BlockDraft, time_based: &TimeBasedSchedule, now: &ProofNow) -> Vec<String> {
    let stamp = now.moment.utc.to_rfc3339();
    let mut ids = Vec::new();
    for id in &draft.packs {
        let Some(pack) = policy_pack(id) else { continue };
        let rule_id = pack_rule_id(id);
        match after.rules.iter_mut().find(|rule| rule.id == rule_id) {
            Some(rule) if rule.seal == Seal::NoSeal => {
                rule.enabled = true;
                rule.schedule = Schedule { time_based: time_based.clone(), usage_based: draft.usage.clone() };
                rule.updated_at = stamp.clone();
            }
            Some(_) => continue,
            None => {
                let mut rule = pack_rule(id, pack.spoken, &stamp);
                rule.name = pack.display_name().to_string();
                rule.schedule = Schedule { time_based: time_based.clone(), usage_based: draft.usage.clone() };
                after.rules.push(rule);
            }
        }
        ids.push(rule_id);
    }
    for topic in &draft.topics {
        let (_, changed) = create_custom(after, topic, &now.moment);
        if let (true, Some(rule)) = (changed, after.rules.last_mut()) {
            rule.schedule = Schedule { time_based: time_based.clone(), usage_based: draft.usage.clone() };
            ids.push(rule.id.clone());
        }
    }
    ids
}

/// A new rule. Apps and websites rules always get the Force Close Penalty; a Whole Device rule
/// has none.
fn new_rule(id: String, name: String, target: Target, time_based: TimeBasedSchedule, draft: &BlockDraft, now: &ProofNow) -> Rule {
    let stamp = now.moment.utc.to_rfc3339();
    Rule {
        id,
        name,
        enabled: true,
        penalty: (!target.is_whole_device()).then_some(Penalty::ForceClosePenalty),
        target,
        schedule: Schedule { time_based, usage_based: draft.usage.clone() },
        pass: Pass::NoPass,
        seal: Seal::NoSeal,
        created_at: stamp.clone(),
        updated_at: stamp,
    }
}

/// The sentence after a saved rule: blocked, allow-only, a device action or a usage limit.
fn result_of(draft: &BlockDraft, targets: &str, span: &str) -> String {
    match &draft.usage {
        Some(UsageLimit::TimeLimit { minutes, .. }) => {
            spec::say("rules.result_usage_time", &[("targets", targets), ("minutes", &say_minutes(*minutes))])
        }
        Some(UsageLimit::SessionLimit { max_sessions, .. }) => {
            spec::say("rules.result_usage_sessions", &[("targets", targets), ("sessions", &max_sessions.to_string())])
        }
        None if draft.device.is_some() => spec::say("rules.result_device", &[("targets", targets), ("span", span)]),
        None if draft.allow_only => spec::say("rules.result_allow", &[("targets", targets), ("span", span)]),
        None => spec::say("rules.result_blocked", &[("targets", targets), ("span", span)]),
    }
}

/// Saves the draft's rules and returns the reply, such as "Blocked YouTube for 1 hour, until
/// 3:42 PM." The website rule's id becomes the frame's `last_rule_id`.
pub fn apply(frame: &mut DialogueFrame, mut draft: BlockDraft, rules_path: &Path, now: &ProofNow) -> String {
    let before = match load_rules(rules_path) {
        Ok(store) => store,
        Err(reply) => return reply,
    };
    let Some(time_based) = draft_schedule(&draft, now) else {
        let reply = ask_missing(frame, &draft);
        frame.draft = Some(draft);
        return reply;
    };
    let mut after = before.clone();
    let mut ids = Vec::new();
    if !draft.sites.is_empty() {
        let name = spec::say("rules.name_sites", &[("sites", &say_sites(&draft.sites))]);
        let target = match draft.allow_only {
            true => Target::AllowOnlyWebsites { allowed_sites: draft.sites.clone(), allowed_topics: Vec::new() },
            false => Target::SpecificWebsites { sites: draft.sites.clone() },
        };
        let rule = new_rule(free_id(&after), name, target, time_based.clone(), &draft, now);
        ids.push(rule.id.clone());
        after.rules.push(rule);
    }
    if !draft.apps.is_empty() {
        let names: Vec<String> = draft.apps.iter().map(|app| app.name.clone()).collect();
        let bundles = draft.apps.iter().map(|app| app.bundle_id.clone()).collect();
        let target = match draft.allow_only {
            true => Target::AllowOnlyApps { allowed_apps: bundles },
            false => Target::SpecificApps { apps: bundles },
        };
        let name = spec::say("rules.name_apps", &[("apps", &joined(&names))]);
        let rule = new_rule(free_id(&after), name, target, time_based.clone(), &draft, now);
        ids.push(rule.id.clone());
        after.rules.push(rule);
    }
    if let Some(action) = draft.device {
        let rule = new_rule(free_id(&after), action.display_name().to_string(), Target::WholeDevice { action }, time_based.clone(), &draft, now);
        ids.push(rule.id.clone());
        after.rules.push(rule);
    }
    ids.extend(add_pack_and_topic_rules(&mut after, &draft, &time_based, now));
    if ids.is_empty() || after.rules.iter().any(|rule| ids.contains(&rule.id) && rule.validate().is_err()) {
        return spec::say("rules.not_made", &[]);
    }
    if let Err(reply) = save_noted(frame, rules_path, &before, &after) {
        return reply;
    }
    let targets = draft_targets(&draft);
    let span = match (draft.pomodoro, draft.routine.is_some()) {
        (true, _) => spec::say("rules.span.pomodoro", &[]),
        (_, true) => spec::say("rules.span.routine", &[]),
        _ => say_span(draft.span(), now),
    };
    let result = result_of(&draft, &targets, &span);
    draft.applied_rule_id = ids.first().cloned();
    frame.last_rule_id = ids.first().cloned();
    frame.draft = Some(draft);
    frame.pending_question = None;
    ask(frame, "rule_applied", &[("result", &result)])
}
