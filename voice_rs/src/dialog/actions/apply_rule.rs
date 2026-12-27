//! Turns a complete block draft into rules at once: one website rule for its sites and sections,
//! one app rule for its installed apps, each with a schedule that starts now. A new block only
//! adds limits, so it needs no seal check; the save goes through the store's atomic save.

use std::path::Path;

use chrono::{DateTime, Duration, Utc};
use leko_core::domain::{pack_rule, ProofNow};
use leko_core::models::{pack_rule_id, policy_pack, Pass, Schedule, Seal, Target, TimeBasedSchedule, UsageLimit};
use leko_core::store::native_json::NativeStore;
use leko_core::TechnologyManagementRule as Rule;

use super::undo_step::save_noted;
use super::{joined, DialogueFrame};
use crate::dialog::rule_draft::{NameChoice, RuleDraft};
use crate::dialog::rule_form::{card_payloads, payload};
use crate::dialog::block_sites::say_sites;
use crate::dialog::slots::{say_span, Span};
use crate::dialog::spoken_length::say_minutes;
use crate::dialog::spec::{self, dialogue_flow::ask};
use crate::custom_rules::create_custom;
use crate::seal_gate::{load_rules, next_rule_id};

/// A fresh `rule-NNN` id from the saved counter.
pub fn free_id(store: &NativeStore, rules_path: &Path) -> String {
    next_rule_id(store, rules_path)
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

/// How a count of apps or websites is worded.
#[derive(Clone, Copy)]
enum Counted {
    /// "the 5 apps you chose", in a question.
    Chosen,
    /// "one of the 5 apps", before "is opened".
    Any,
    /// "5 apps", in the sentence after a save.
    Plain,
}

/// The count of `n` targets whose names read `named`, or None while the names are the shorter
/// way to say them. One target is always named.
fn counted(named: &str, n: usize, count_key: &str, form: Counted) -> Option<String> {
    let count = spec::say(count_key, &[("n", &n.to_string())]);
    let chosen = spec::say("rules.count_chosen", &[("count", &count)]);
    if n < 2 || chosen.chars().count() >= named.chars().count() {
        return None;
    }
    Some(match form {
        Counted::Chosen => chosen,
        Counted::Any => spec::say("rules.count_any", &[("count", &count)]),
        Counted::Plain => count,
    })
}

/// What the draft blocks, for a question: named the way the user said it, or as a count.
pub fn draft_targets(draft: &RuleDraft) -> String {
    targets_as(draft, Counted::Chosen)
}

/// What the draft blocks, for the question that ends in "is opened".
pub fn opened_targets(draft: &RuleDraft) -> String {
    targets_as(draft, Counted::Any)
}

fn targets_as(draft: &RuleDraft, form: Counted) -> String {
    let mut items = Vec::new();
    if !draft.sites.is_empty() {
        let named = say_sites(&draft.sites);
        items.push(counted(&named, draft.sites.len(), "rules.count_sites", form).unwrap_or(named));
    }
    let apps: Vec<String> = draft.apps.iter().map(|app| spec::say("rules.phrase_app", &[("app", &app.name)])).collect();
    match counted(&joined(&apps), apps.len(), "rules.count_apps", form) {
        Some(count) => items.push(count),
        None => items.extend(apps),
    }
    for id in &draft.packs {
        let spoken = policy_pack(id).map_or(id.as_str(), |pack| pack.spoken);
        items.push(spec::say("packs.phrase_pack", &[("pack", spoken)]));
    }
    items.extend(draft.topics.iter().map(|topic| spec::say("rules.phrase_custom", &[("topic", topic)])));
    items.extend(draft.device.map(|action| action.display_name().to_string()));
    joined(&items)
}

/// The next question for a draft that is not complete: the schedule when a target is known,
/// else the target question that is already open, else the website question. A sentence that
/// named no target never moves an open target question on to the next step.
pub fn ask_missing(frame: &mut DialogueFrame, draft: &RuleDraft) -> String {
    const TARGET_NODES: &[&str] = &["ask_target_kind", "ask_app_kind", "ask_website_kind", "ask_device_action", "pick_app", "pick_topic"];
    if draft.has_target() {
        return ask(frame, "ask_schedule", &[("target", &draft_targets(draft))]);
    }
    let node = frame.open.clone().filter(|open| TARGET_NODES.contains(&open.as_str()));
    ask(frame, node.as_deref().unwrap_or("pick_site"), &[])
}

/// The schedule a draft asks for: Pomodoro, else its length starting at `now`.
fn draft_schedule(draft: &RuleDraft, now: &ProofNow) -> Option<TimeBasedSchedule> {
    if let Some((days, window)) = &draft.routine {
        return Some(TimeBasedSchedule::RoutineSchedule { days: days.clone(), windows: vec![window.clone()] });
    }
    if draft.usage.is_some() {
        return Some(TimeBasedSchedule::AlwaysOnSchedule);
    }
    if draft.pomodoro {
        let (work_minutes, break_minutes, cycles) = draft.pomodoro_cycle.unwrap_or((25, 5, 4));
        return Some(TimeBasedSchedule::PomodoroSchedule {
            work_minutes,
            break_minutes,
            cycles,
            started_at: Some(now.moment.utc.to_rfc3339()),
        });
    }
    schedule_for(draft.span(), now)
}

/// Adds the draft's policy pack and custom topic rules, each on `time_based`. A pack that already
/// has an unsealed rule is switched on with the new schedule; a sealed one is left alone.
fn add_pack_and_topic_rules(after: &mut NativeStore, draft: &RuleDraft, time_based: &TimeBasedSchedule, now: &ProofNow, rules_path: &Path) -> Vec<String> {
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
        let (_, changed) = create_custom(after, topic, &now.moment, rules_path);
        if let (true, Some(rule)) = (changed, after.rules.last_mut()) {
            rule.schedule = Schedule { time_based: time_based.clone(), usage_based: draft.usage.clone() };
            ids.push(rule.id.clone());
        }
    }
    ids
}

/// "Rule 007" for `rule-007`: the default name always carries the number of the saved id.
pub fn default_name(id: &str) -> String {
    format!("Rule {}", id.trim_start_matches("rule-"))
}

/// The name a new rule is saved with: the user's choice, else the name made from its target.
/// A typed name goes on the first rule of the draft only.
fn chosen_name(draft: &RuleDraft, first: bool, id: &str, suggested: String) -> String {
    match &draft.name {
        Some(NameChoice::Default) => default_name(id),
        Some(NameChoice::Typed(text)) if first && !text.trim().is_empty() => text.trim().to_string(),
        _ => suggested,
    }
}

/// `name`, or "YouTube 2", "YouTube 3" and so on when a saved rule already has it.
fn unique_name(rules: &[Rule], name: String) -> String {
    let taken = |text: &str| rules.iter().any(|rule| rule.name.eq_ignore_ascii_case(text));
    if !taken(&name) {
        return name;
    }
    let mut number = 2;
    while taken(&format!("{name} {number}")) {
        number += 1;
    }
    format!("{name} {number}")
}

/// The name made from the draft's first target, said the way the user said it.
pub fn suggested_name(draft: &RuleDraft) -> String {
    if !draft.sites.is_empty() {
        spec::say("rules.name_sites", &[("sites", &say_sites(&draft.sites))])
    } else if !draft.apps.is_empty() {
        let names: Vec<String> = draft.apps.iter().map(|app| app.name.clone()).collect();
        spec::say("rules.name_apps", &[("apps", &joined(&names))])
    } else if let Some(action) = draft.device {
        action.display_name().to_string()
    } else {
        draft_targets(draft)
    }
}

/// A new rule. Apps and websites rules get the draft's penalty, Force Close by default; a Whole
/// Device rule has none.
fn new_rule(id: String, name: String, target: Target, time_based: TimeBasedSchedule, draft: &RuleDraft, now: &ProofNow) -> Rule {
    let stamp = now.moment.utc.to_rfc3339();
    Rule {
        id,
        name,
        enabled: true,
        penalty: (!target.is_whole_device()).then(|| draft.penalty.unwrap_or_default()),
        target,
        schedule: Schedule { time_based, usage_based: draft.usage.clone() },
        pass: Pass::NoPass,
        seal: Seal::NoSeal,
        created_at: stamp.clone(),
        updated_at: stamp,
    }
}

/// The dialogue key of how `period` is said: "a day", "a week" or "a month".
fn per_key(period: &leko_core::models::Period) -> &'static str {
    match period {
        leko_core::models::Period::Daily => "rules.per_daily",
        leko_core::models::Period::Weekly => "rules.per_weekly",
        leko_core::models::Period::Monthly => "rules.per_monthly",
    }
}

/// The sentence after a saved rule: blocked, allow-only, a device action or a usage limit.
fn result_of(draft: &RuleDraft, targets: &str, span: &str) -> String {
    match &draft.usage {
        Some(UsageLimit::TimeLimit { minutes, period, .. }) => {
            let period = spec::say(per_key(period), &[]);
            spec::say("rules.result_usage_time", &[("targets", targets), ("minutes", &say_minutes(*minutes)), ("period", &period)])
        }
        Some(UsageLimit::SessionLimit { max_sessions, period }) => {
            let period = spec::say(per_key(period), &[]);
            spec::say("rules.result_usage_sessions", &[("targets", targets), ("sessions", &max_sessions.to_string()), ("period", &period)])
        }
        None if draft.device.is_some() => spec::say("rules.result_device", &[("targets", targets), ("span", span)]),
        None if draft.allow_only => spec::say("rules.result_allow", &[("targets", targets), ("span", span)]),
        None => spec::say("rules.result_blocked", &[("targets", targets), ("span", span)]),
    }
}

/// Saves the draft's rules and returns the reply, such as "Blocked YouTube for 1 hour, until
/// 3:42 PM." The website rule's id becomes the frame's `last_rule_id`.
pub fn apply(frame: &mut DialogueFrame, mut draft: RuleDraft, rules_path: &Path, now: &ProofNow) -> String {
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
        let suggested = spec::say("rules.name_sites", &[("sites", &say_sites(&draft.sites))]);
        let target = match draft.allow_only {
            true => Target::AllowOnlyWebsites { allowed_sites: draft.sites.clone(), allowed_topics: Vec::new() },
            false => Target::SpecificWebsites { sites: draft.sites.clone() },
        };
        let id = free_id(&after, rules_path);
        let name = unique_name(&after.rules, chosen_name(&draft, ids.is_empty(), &id, suggested));
        let rule = new_rule(id, name, target, time_based.clone(), &draft, now);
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
        let suggested = spec::say("rules.name_apps", &[("apps", &joined(&names))]);
        let id = free_id(&after, rules_path);
        let name = unique_name(&after.rules, chosen_name(&draft, ids.is_empty(), &id, suggested));
        let rule = new_rule(id, name, target, time_based.clone(), &draft, now);
        ids.push(rule.id.clone());
        after.rules.push(rule);
    }
    if let Some(action) = draft.device {
        let id = free_id(&after, rules_path);
        let name = unique_name(&after.rules, chosen_name(&draft, ids.is_empty(), &id, action.display_name().to_string()));
        let rule = new_rule(id, name, Target::WholeDevice { action }, time_based.clone(), &draft, now);
        ids.push(rule.id.clone());
        after.rules.push(rule);
    }
    ids.extend(add_pack_and_topic_rules(&mut after, &draft, &time_based, now, rules_path));
    if ids.is_empty() || after.rules.iter().any(|rule| ids.contains(&rule.id) && rule.validate().is_err()) {
        return spec::say("rules.not_made", &[]);
    }
    if let Err(reply) = save_noted(frame, rules_path, &before, &after) {
        return reply;
    }
    let made = ids.first().and_then(|id| after.rules.iter().find(|rule| &rule.id == id));
    let targets = targets_as(&draft, Counted::Plain);
    let span = match (draft.pomodoro, draft.routine.is_some()) {
        (true, _) => spec::say("rules.span.pomodoro", &[]),
        (_, true) => spec::say("rules.span.routine", &[]),
        _ => say_span(draft.span(), now),
    };
    let result = result_of(&draft, &targets, &span);
    frame.payload = made.map(|rule| {
        let created = spec::say("outcome.created", &[("name", &rule.name), ("result", &result)]);
        card_payloads::created_card(payload::rule_form(rule, false), &rule.name, &created)
    });
    draft.applied_rule_id = ids.first().cloned();
    frame.last_rule_id = ids.first().cloned();
    frame.draft = Some(draft);
    frame.pending_question = None;
    ask(frame, "rule_applied", &[("result", &result)])
}
