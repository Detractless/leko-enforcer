//! Runs the checked tool calls on the same guarded paths Instant uses. Nothing here saves a rule or
//! judges a seal: every change goes through the edit gate, the pass code or the app's own question,
//! and what those paths answer is what the user reads.

use crate::app_catalog::name_match::{find, Found};
use crate::dialog::actions::confirm_steps::ask_delete;
use crate::dialog::actions::turn_off::switch;
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::{apply_rule, undo_step, DialogueFrame};
use crate::dialog::rule_draft::RuleDraft;
use crate::dialog::rule_edit::edit_turn::apply_to;
use crate::dialog::rule_edit::read_edit::Edit;
use crate::dialog::rule_form::payload;
use crate::dialog::setup::rule_view::unlock_step;
use crate::dialog::setup::{InstalledApp, LiveSetupSnapshot};
use crate::dialog::slots::Span;
use crate::dialog::term_help::{explain, terms};
use crate::dialog::usage_answers::ask_reader::Target;
use crate::dialog::usage_answers::spent_top_answers::spent;
use crate::seal_gate::{by_id, load_rules, IdChange};

use super::model_reply::{Call, When};

fn app_named(name: &str, apps: &[InstalledApp]) -> Option<InstalledApp> {
    match find(name, apps) {
        Found::One(app) if !app.bundle_id.is_empty() => Some(app.clone()),
        _ => None,
    }
}

/// Checks the calls against the real setup before any of them runs: every rule is there, every app
/// name fits one installed app, and a new rule or a delete is the only change. With a rules file
/// that cannot be read the change itself reports that.
pub fn check(calls: &[Call], snap: &LiveSetupSnapshot) -> Result<(), String> {
    let changes = calls.iter().filter(|call| !call.reads()).count();
    for call in calls {
        if changes > 1 && matches!(call, Call::AddRule { .. } | Call::Delete { .. }) {
            return Err("a new rule or a delete must be the only change".to_string());
        }
        if call.rule_id().is_some_and(|id| !snap.unreadable && snap.rule(id).is_none()) {
            return Err("there is no such rule".to_string());
        }
        if let Call::AddRule { apps, .. } = call {
            if apps.iter().any(|name| app_named(name, &snap.apps).is_none()) {
                return Err("an app name does not fit one installed app".to_string());
            }
        }
    }
    Ok(())
}

fn add_rule(frame: &mut DialogueFrame, sites: &[String], apps: &[String], when: &When, input: &TurnIn) -> String {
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
    }
    apply_rule::apply(frame, draft, input.rules_path, &input.now)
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
        frame.payload = Some(payload::rule_form(rule, false));
    }
    let reply = applied.result.reply;
    match input.snap().rule(rule_id) {
        Some(view) if applied.result.sealed => format!("{reply} {}", unlock_step(view, &input.now)),
        _ => reply,
    }
}

/// The app's own question before a rule goes away; a sealed rule is kept and the reply says so.
fn delete(frame: &mut DialogueFrame, rule_id: &str, input: &TurnIn) -> String {
    frame.last_rule_id = Some(rule_id.to_string());
    ask_delete(frame, "", &[], &input.snap(), &input.now)
}

/// True when `sites` are all the rule has, so taking them away would leave an empty rule.
fn takes_all(rule_id: &str, sites: &[String], snap: &LiveSetupSnapshot) -> bool {
    snap.rule(rule_id).is_some_and(|view| {
        let mut have = view.sites.iter().chain(&view.sections).peekable();
        have.peek().is_some() && have.all(|site| sites.contains(site))
    })
}

/// Runs one checked call and returns the app's own words for what happened.
pub fn run(call: &Call, frame: &mut DialogueFrame, input: &TurnIn) -> String {
    let (path, now) = (input.rules_path, &input.now);
    let reply = match call {
        Call::SeeUsage { name, period } => {
            let target = name.clone().map_or(Target::Mac, Target::Name);
            return spent(&target, *period, path, now);
        }
        Call::ExplainWord { word } => return terms::named(word).map_or_else(|| explain::unknown(word), explain::explain),
        Call::AddRule { sites, apps, when } => return add_rule(frame, sites, apps, when, input),
        Call::Delete { rule_id } => return delete(frame, rule_id, input),
        Call::SetSites { rule_id, sites, remove: true } if takes_all(rule_id, sites, &input.snap()) => return delete(frame, rule_id, input),
        Call::SetSites { rule_id, sites, remove } => edit(frame, rule_id, &Edit::Sites { sites: sites.clone(), remove: *remove }, input),
        Call::SetSchedule { rule_id, when } => {
            let change = match when {
                When::Always => Edit::Span(Span::AlwaysOn),
                When::Minutes(minutes) => Edit::Span(Span::Minutes(*minutes)),
                When::Routine(days, window) => Edit::Routine(days.clone(), window.clone()),
            };
            edit(frame, rule_id, &change, input)
        }
        Call::Rename { rule_id, name } => edit(frame, rule_id, &Edit::Rename(name.clone()), input),
        // Instant's own switch: a sealed rule is answered with its unlock step, and undo works.
        Call::Turn { rule_id, on } if input.snap().rule(rule_id).is_some() => {
            switch(frame, std::slice::from_ref(rule_id), *on, &[], &input.snap(), path, now)
        }
        Call::Turn { rule_id, on } => by_id(rule_id, if *on { IdChange::TurnOn } else { IdChange::TurnOff }, path, now),
        Call::Seal { rule_id } => by_id(rule_id, IdChange::Seal, path, now),
        Call::Pass { rule_id } => by_id(rule_id, IdChange::Pass, path, now),
        Call::Pomodoro { rule_id } => by_id(rule_id, IdChange::Pomodoro, path, now),
    };
    frame.last_rule_id = call.rule_id().map(str::to_string);
    reply
}
