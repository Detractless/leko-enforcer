//! Runs the checked tool calls on the same guarded paths Instant uses. Nothing here saves a rule or
//! judges a seal: every change goes through the edit gate, the pass code or the app's own question,
//! and what those paths answer is what the user reads.

use crate::app_catalog::name_match::{find, Found};
use crate::dialog::actions::confirm_steps::ask_delete;
use crate::dialog::actions::turn_off::switch;
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::{apply_rule, rule_targets, undo_step, DialogueFrame};
use crate::dialog::rule_draft::RuleDraft;
use crate::dialog::rule_edit::edit_turn::apply_to;
use crate::dialog::rule_edit::read_edit::Edit;
use crate::dialog::rule_form::payload;
use crate::dialog::setup::rule_view::{unlock_step, RuleView};
use crate::dialog::setup::{InstalledApp, LiveSetupSnapshot};
use crate::dialog::slots::Span;
use crate::dialog::spec;
use crate::dialog::term_help::{explain, terms};
use crate::dialog::usage_answers::period_words::{self, Period};
use crate::dialog::usage_answers::spent_top_answers::{look_up, Look};
use crate::seal_gate::{by_id, load_rules, IdChange};
use chrono::Timelike;
use leko_core::domain::ProofNow;
use leko_core::models::{TimeBasedSchedule, Window};
use serde_json::Value;

use super::model_reply::{Call, When};
use super::rule_lines::{routine_words, runs};
use super::talk_memory::{adds_days, day_range, days_in, doubts, late_clocks, names_time, only_question, plain_length, wants_on, words_of};

/// The one installed app a name fits; None when it fits none or more than one.
pub fn app_named(name: &str, apps: &[InstalledApp]) -> Option<InstalledApp> {
    match find(name, apps) {
        Found::One(app) if !app.bundle_id.is_empty() => Some(app.clone()),
        _ => None,
    }
}

/// A part of a schedule made whole with what the rule has now: the days and hours of its one window,
/// or every day for a rule that runs all the time. A new end for a rule that runs once is the minutes
/// from now until then. None when that leaves a gap.
pub fn whole(when: &When, view: &RuleView, now: &ProofNow) -> Option<When> {
    let When::Part { days, start, end } = when else { return Some(when.clone()) };
    let (had_days, had) = match &view.rule.schedule.time_based {
        TimeBasedSchedule::OneTimeSchedule { .. } if days.is_none() && start.is_none() => {
            let here = now.moment.utc.with_timezone(&now.moment.zone);
            let left = (*end)? + 1440 - (here.hour() * 60 + here.minute());
            return Some(When::Minutes((left - 1) % 1440 + 1));
        }
        TimeBasedSchedule::RoutineSchedule { days, windows } if windows.len() == 1 => (days.clone(), windows.first()),
        TimeBasedSchedule::AlwaysOnSchedule => ((1..=7).collect(), None),
        _ => return None,
    };
    let window = Window { start_minute: start.or(had.map(|w| w.start_minute))?, end_minute: end.or(had.map(|w| w.end_minute))? };
    (window.start_minute != window.end_minute).then(|| When::Routine(days.clone().unwrap_or(had_days), window))
}

/// Checks the calls against the real setup before any of them runs: every rule is there, every app
/// name fits one installed app, a part of a schedule fits what the rule has, and a new rule or a
/// delete is the only change. With a rules file that cannot be read the change itself reports that.
/// With `open_rule` the app names are left to the rule being made, which asks its question again.
pub fn check(calls: &[Call], snap: &LiveSetupSnapshot, now: &ProofNow, open_rule: bool) -> Result<(), String> {
    let changes = calls.iter().filter(|call| !call.reads()).count();
    for call in calls {
        if changes > 1 && matches!(call, Call::AddRule { .. } | Call::Delete { .. }) {
            return Err("a new rule or a delete must be the only change".to_string());
        }
        if call.rule_id().is_some_and(|id| !snap.unreadable && snap.rule(id).is_none()) {
            return Err("there is no such rule".to_string());
        }
        if let Call::SetSchedule { rule_id, when } = call {
            if snap.rule(rule_id).is_some_and(|view| whole(when, view, now).is_none()) {
                return Err("this rule has no days and hours yet, so days, start and end are all needed".to_string());
            }
        }
        if let Call::AddRule { apps, .. } = call {
            if !open_rule && apps.iter().any(|name| app_named(name, &snap.apps).is_none()) {
                return Err("an app name does not fit one installed app".to_string());
            }
        }
    }
    Ok(())
}

/// Why a call would leave everything as it is, in words for the model; None when it does something.
pub fn idle(call: &Call, snap: &LiveSetupSnapshot, now: &ProofNow) -> Option<String> {
    let runs_so = |view: &RuleView, when: &When| match (whole(when, view, now), &view.rule.schedule.time_based) {
        (Some(When::Routine(days, window)), TimeBasedSchedule::RoutineSchedule { days: had, windows }) => days == *had && *windows == [window],
        (Some(When::Always), TimeBasedSchedule::AlwaysOnSchedule) => view.rule.schedule.usage_based.is_none(),
        _ => false,
    };
    let view = snap.rule(call.rule_id()?)?;
    let has = |site: &String| view.sites.contains(site) || view.sections.contains(site);
    match call {
        Call::Turn { on, .. } if *on == view.enabled => Some(format!("that rule is already {}", if *on { "on" } else { "off" })),
        Call::SetSchedule { when, .. } if runs_so(view, when) => Some(format!("that rule already runs {}", runs(&view.rule))),
        Call::SetSites { sites, remove: false, .. } if sites.iter().all(has) => Some("those sites are already in that rule".to_string()),
        Call::SetSites { sites, remove: true, .. } if !sites.iter().any(has) => Some("those sites are not in that rule".to_string()),
        _ => None,
    }
}

/// Holds the new days of a rule to the ones the message names: "leave Fridays out" changes Friday
/// only, and "add Saturday" keeps the days the rule has. Left alone when the message says more than
/// names of days, as "Monday to Friday" does.
fn hold_days(call: &mut Call, words: &[String], snap: &LiveSetupSnapshot) {
    let (named, adds) = (days_in(words), adds_days(words));
    let more = ["weekday", "weekdays", "weekend", "weekends", "every", "daily", "all", "only", "just", "instead"];
    let Call::SetSchedule { rule_id, when: When::Routine(days, _) | When::Part { days: Some(days), .. } } = call else { return };
    let Some(TimeBasedSchedule::RoutineSchedule { days: had, .. }) = snap.rule(rule_id).map(|view| &view.rule.schedule.time_based) else { return };
    let other = named.is_empty() || day_range(words) || words.iter().any(|word| more.contains(&word.as_str()));
    if !adds && (other || *days == named) {
        return;
    }
    let held: Vec<u32> = (1..=7)
        .filter(|day| match named.contains(day) {
            true => adds || days.contains(day),
            false => had.contains(day) || other && days.contains(day),
        })
        .collect();
    if !held.is_empty() {
        *days = held;
    }
}

/// Puts right what the message itself says and small models get wrong: a plain length written as clock
/// times, evening hours written as morning hours, days nobody named, and a look-up of something else.
/// A call that changes nothing is dropped when another one is left.
pub fn mend(calls: &mut Vec<Call>, message: &str, snap: &LiveSetupSnapshot, now: &ProofNow) {
    let words = words_of(message);
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.trim_end_matches('s')));
    let late = has(&["evening", "afternoon", "night", "tonight"]) && !has(&["morning", "midnight"]);
    // "1 to 5 at night" is right as it is; "8 to 11 at night" is not.
    let least = if has(&["night", "tonight"]) { 360 } else { 60 };
    let (length, later, named) = (plain_length(message), late_clocks(&words), period_words::read(&message.to_lowercase()));
    for call in calls.iter_mut() {
        hold_days(call, &words, snap);
        let routine = call.rule_id().and_then(|id| snap.rule(id)).is_some_and(|view| matches!(view.rule.schedule.time_based, TimeBasedSchedule::RoutineSchedule { .. }));
        match call {
            Call::AddRule { when, .. } | Call::SetSchedule { when, .. } => match (when, length) {
                (when @ (When::Routine(..) | When::Part { .. }), Some(minutes)) if !routine => *when = When::Minutes(minutes),
                (When::Routine(_, Window { start_minute: start, end_minute: end }) | When::Part { start: Some(start), end: Some(end), .. }, _) => {
                    let both = late && *start >= least && *start < *end && *end < 720;
                    let had = [*start, *end];
                    for clock in [start, end] {
                        let one = later.contains(clock) && !had.contains(&(*clock + 720));
                        *clock += if both || one { 720 } else { 0 };
                    }
                }
                (When::Part { start, end, .. }, _) => {
                    for clock in start.iter_mut().chain(end) {
                        *clock += if later.contains(clock) { 720 } else { 0 };
                    }
                }
                _ => {}
            },
            Call::SeeUsage { period, .. } | Call::SeeMost { period } | Call::SeeAll { period } if !matches!(named, Period::Today | Period::LastDays(_)) => *period = named,
            _ => {}
        }
    }
    if calls.iter().any(|call| idle(call, snap, now).is_none()) {
        calls.retain(|call| idle(call, snap, now).is_none());
    }
}

/// Why a change may not follow this message: the user only asks. A new rule after "should I" is not
/// refused here, it is asked about with `ask_when`.
pub fn only_asked(calls: &[Call], message: &str) -> Option<String> {
    let new = |call: &Call| matches!(call, Call::AddRule { .. });
    let asked = |call: &Call| !call.reads() && (only_question(message) || doubts(message) && !new(call));
    calls.iter().any(asked).then(|| "the user only asks a question, so change nothing and answer it in words".to_string())
}

/// Why a rule may not change that neither the message nor the two lines before it name: "block it"
/// after talk of a site in no rule, or a site that is the whole message.
pub fn unnamed_rule(calls: &[Call], message: &str, talk: &[Value], snap: &LiveSetupSnapshot) -> Option<String> {
    let words = words_of(message);
    let points = words.iter().any(|word| matches!(word.as_str(), "it" | "that" | "this" | "them" | "those"));
    let said: Vec<String> = talk.iter().rev().take(2).filter_map(|line| line["text"].as_str()).chain([message]).flat_map(words_of).collect();
    let named = |view: &RuleView| {
        let of_name = words_of(&view.name).into_iter().filter(|word| !matches!(word.as_str(), "block" | "rule" | "the" | "my"));
        let of_sites = view.sites.iter().flat_map(|site| [site.to_lowercase(), site.split('.').next().unwrap_or(site).to_lowercase()]);
        of_name.chain(of_sites).any(|part| said.contains(&part))
    };
    calls.iter().find_map(|call| {
        let view = snap.rule(call.rule_id()?)?;
        let into = matches!(call, Call::SetSites { remove: false, .. });
        if named(view) || view.sites.is_empty() {
            return None;
        }
        match words.len() < 3 {
            true if into => Some("the user did not name that rule; the site is for a new rule, so ask when it should run".to_string()),
            false if points => Some("the user does not mean that rule; look at what was said just before, and use add_rule for a site that is in no rule yet".to_string()),
            _ => None,
        }
    })
}

/// Why a rule may not be turned the other way than the message says.
pub fn turned_wrong(calls: &[Call], message: &str) -> Option<String> {
    let wanted = wants_on(&words_of(message))?;
    let wrong = calls.iter().any(|call| matches!(call, Call::Turn { on, .. } if *on != wanted));
    wrong.then(|| format!("the user wants it {}, so on must be {wanted}", if wanted { "blocked" } else { "unblocked" }))
}

/// Why a new rule without its whole schedule may not follow a message that says when it runs.
pub fn no_schedule(calls: &[Call], message: &str) -> Option<String> {
    let part = calls.iter().any(|call| matches!(call, Call::AddRule { when: When::Part { .. }, .. }));
    (part && names_time(message)).then(|| "a new rule needs days, start and end together, or minutes, or always".to_string())
}

/// The new rule as a draft whose schedule the app must ask for, when the user only asks about it, when
/// neither the message nor the two lines before it say a time, or when the model left the schedule
/// out. None when the rule may be made.
pub fn ask_when(calls: &[Call], message: &str, talk: &[Value], snap: &LiveSetupSnapshot) -> Option<RuleDraft> {
    let (sites, apps, part) = calls.iter().find_map(|call| match call {
        Call::AddRule { sites, apps, when, .. } => Some((sites, apps, matches!(when, When::Part { .. }))),
        _ => None,
    })?;
    let told = talk.iter().rev().take(2).filter_map(|line| line["text"].as_str()).chain([message]).any(names_time);
    let apps = apps.iter().filter_map(|name| app_named(name, &snap.apps)).collect();
    (doubts(message) || !told || part).then(|| RuleDraft { sites: sites.clone(), apps, asked_by_model: true, ..RuleDraft::default() })
}

/// The new rule a model asked for as a draft with its sites, its apps and the schedule it named.
pub fn new_draft(sites: &[String], apps: &[String], when: &When, input: &TurnIn) -> RuleDraft {
    let installed = input.apps.apps();
    let mut draft = RuleDraft {
        sites: sites.to_vec(),
        apps: apps.iter().filter_map(|name| app_named(name, &installed)).collect(),
        ..RuleDraft::default()
    };
    match when {
        When::Always => draft.always_on = true,
        When::Minutes(minutes) => draft.minutes = Some(*minutes),
        When::Routine(days, window) => draft.routine = Some((days.clone(), window.clone())),
        // The reader refuses a new rule with only a part, and a draft with no length is only asked about.
        When::Part { .. } => {}
    }
    draft
}

/// A new rule from a model's request, saved at once (the Instant path).
fn add_rule(frame: &mut DialogueFrame, sites: &[String], apps: &[String], when: &When, input: &TurnIn) -> String {
    let reply = apply_rule::apply(frame, new_draft(sites, apps, when, input), input.rules_path, &input.now);
    match when {
        // Said with its days and hours, so a wrong one is heard at once.
        When::Routine(days, window) => reply.replace(&spec::say("rules.span.routine", &[]), &routine_words(days, std::slice::from_ref(window))),
        _ => reply,
    }
}

/// The new value after "X now has a new schedule" or "a new target", so a wrong one is heard at
/// once and the talk holds the right one. Any other reply stays as it is.
fn with_value(reply: String, view: &RuleView, snap: &LiveSetupSnapshot) -> String {
    let landed = |field: &str| reply == spec::say("edit.done_field", &[("name", &view.name), ("field", field)]);
    let (field, value) = match (landed("schedule"), landed("target")) {
        (true, _) => ("schedule", runs(&view.rule)),
        (_, true) => ("target", rule_targets(view, snap)),
        _ => return reply,
    };
    let change = spec::say("staged.change_set", &[("field", field), ("value", &value)]);
    spec::say("outcome.updated", &[("name", &view.name), ("changes", &change)])
}

/// One edit by id through the edit gate, with the rule's card and an undo step as for a spoken edit.
fn edit(frame: &mut DialogueFrame, rule_id: &str, edit: &Edit, input: &TurnIn) -> String {
    let applied = apply_to(rule_id, edit, input.rules_path, &input.now);
    if let (Some(before), Ok(after)) = (&applied.before, load_rules(input.rules_path)) {
        let step = undo_step::diff(before, &after);
        if !step.changes.is_empty() {
            frame.undo = Some(step);
        }
    }
    if let Some(rule) = &applied.rule {
        frame.payload = Some(crate::dialog::rule_form::description_entry::with_saved(payload::rule_form(rule, false), rule, input.rules_path, None));
    }
    let reply = applied.result.reply;
    let snap = input.snap();
    match snap.rule(rule_id) {
        Some(view) if applied.result.sealed => format!("{reply} {}", unlock_step(view, &input.now)),
        Some(view) => with_value(reply, view, &snap),
        None => reply,
    }
}

/// The app's own question before a rule goes away; a sealed rule is kept and the reply says so.
fn delete(frame: &mut DialogueFrame, rule_id: &str, input: &TurnIn) -> String {
    frame.last_rule_id = Some(rule_id.to_string());
    ask_delete(frame, "", &[], &input.snap(), &input.now)
}

/// True when `sites` are all the rule has, so taking them away would leave an empty rule.
pub fn takes_all(rule_id: &str, sites: &[String], snap: &LiveSetupSnapshot) -> bool {
    snap.rule(rule_id).is_some_and(|view| {
        let mut have = view.sites.iter().chain(&view.sections).peekable();
        have.peek().is_some() && have.all(|site| sites.contains(site))
    })
}

/// Runs one checked call and returns the app's own words for what happened.
pub fn run(call: &Call, frame: &mut DialogueFrame, input: &TurnIn) -> String {
    let (path, now) = (input.rules_path, &input.now);
    let reply = match call {
        Call::SeeUsage { name, period } => return look_up(name.clone().map_or(Look::Total, Look::Name), *period, &words_of(input.text), path, now),
        Call::SeeMost { period } => return look_up(Look::Most, *period, &words_of(input.text), path, now),
        Call::SeeAll { period } => return look_up(Look::All, *period, &words_of(input.text), path, now),
        Call::ExplainWord { word } => return terms::named(word).map_or_else(|| explain::unknown(word), explain::explain),
        Call::Show(shown) => return crate::dialog::model_calls::show_run::run(shown, frame, input),
        Call::AddRule { sites, apps, when, .. } => return add_rule(frame, sites, apps, when, input),
        Call::Delete { rule_id } => return delete(frame, rule_id, input),
        Call::SetSites { rule_id, sites, remove: true } if takes_all(rule_id, sites, &input.snap()) => return delete(frame, rule_id, input),
        Call::SetSites { rule_id, sites, remove } => edit(frame, rule_id, &Edit::Sites { sites: sites.clone(), remove: *remove }, input),
        Call::SetSchedule { rule_id, when } => {
            let filled = input.snap().rule(rule_id).map_or_else(|| Some(when.clone()), |view| whole(when, view, now));
            let change = match filled {
                Some(When::Always) => Edit::Span(Span::AlwaysOn),
                Some(When::Minutes(minutes)) => Edit::Span(Span::Minutes(minutes)),
                Some(When::Routine(days, window)) => Edit::Routine(days, window),
                Some(When::Part { .. }) | None => return spec::say("edit.rule_gone", &[]),
            };
            edit(frame, rule_id, &change, input)
        }
        Call::Rename { rule_id, name } => edit(frame, rule_id, &Edit::Rename(name.clone()), input),
        Call::Describe { rule_id, text } => return crate::dialog::rule_edit::describe_call::stage(frame, rule_id, text, input),
        // Instant's own switch: a sealed rule is answered with its unlock step, and undo works.
        Call::Turn { rule_id, on } if input.snap().rule(rule_id).is_some() => {
            switch(frame, std::slice::from_ref(rule_id), *on, &[], &input.snap(), path, now)
        }
        Call::Turn { rule_id, on } => by_id(rule_id, if *on { IdChange::TurnOn } else { IdChange::TurnOff }, path, now),
        Call::Seal { rule_id } => by_id(rule_id, IdChange::Seal, path, now),
        Call::Pass { rule_id } => by_id(rule_id, IdChange::Pass, path, now),
        Call::Pomodoro { rule_id } => by_id(rule_id, IdChange::Pomodoro, path, now),
        // A press is read before any call runs, so one that gets here was not carried out.
        Call::Press { .. } => return spec::say("errors.press_refused", &[]),
    };
    frame.last_rule_id = call.rule_id().map(str::to_string);
    reply
}
