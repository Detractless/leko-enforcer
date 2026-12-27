//! What a picked model's change becomes before anything is saved: a ready-to-save card for a new
//! rule, the rule's edit card with the change waiting, one yes/no question for on/off, or the app's
//! own seal and delete questions. Only the user's yes saves; this file writes nothing to the rules.
//! With two rules in one reply the first is drafted and the rest are named as left out.

use super::waiting_edit::{minutes_choice, routine_choice, SITES_ADD, SITES_REMOVE};
use crate::dialog::actions::confirm_steps::{ask_delete, ask_seal};
use crate::dialog::actions::turn_off::{holds, sealed_reply};
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::{apply_rule, joined, DialogueFrame, EditMode, PendingQuestion};
use crate::dialog::block_step::{explicit_cancel, is_no, is_yes, plain};
use crate::dialog::rule_edit::{description_edit, staged_edits};
use crate::dialog::rule_form::review_step;
use crate::dialog::spec;
use crate::dialog::spec::dialogue_flow::ask;
use crate::harness::model_reply::{Call, When};
use crate::harness::tool_run::{new_draft, run as run_now, takes_all, whole};
use crate::seal_gate::load_rules;

/// Drops what a model's change left waiting: its question, its draft and its edit card.
pub fn drop_waiting(frame: &mut DialogueFrame) {
    frame.cancel_waiting();
    frame.model_asked = false;
}

/// For a draft or question a picked model made and the user has not answered: whether `text` is the
/// user's answer to it (so the app reads it) or a new message (so the model hears it and the old
/// draft is dropped). None when no such draft waits.
pub fn is_answer(frame: &DialogueFrame, text: &str) -> Option<bool> {
    let open = frame.open.as_deref().unwrap_or_default();
    // Only a model's change opens the on/off question, so it is the model's for as long as it
    // waits, also after a turn the app answered itself because the model failed.
    let node = if matches!(frame.pending_question, Some(PendingQuestion::TurnRules { .. })) {
        "confirm_turn"
    } else if frame.edit.as_ref().is_some_and(|mode| mode.by_model) {
        "edit_card"
    } else if frame.draft.as_ref().is_some_and(|draft| draft.asked_by_model && !draft.is_applied()) && open == "review_rule" {
        "review_rule"
    } else {
        return None;
    };
    let said = plain(text);
    let chips = spec::node(node).is_some_and(|node| spec::only_an_option(&node, text));
    let own = ["save", "save changes", "cancel", "cancel edit"].contains(&said.as_str());
    Some(chips || own || is_yes(&said) || is_no(&said) || explicit_cancel(text))
}

/// At the end of a turn that opened nothing else: a model's on/off question that still waits is
/// shown again with its buttons, so no later yes answers a question that is not on screen.
pub fn show_waiting(frame: &mut DialogueFrame) {
    if frame.next_open.is_none() && matches!(frame.pending_question, Some(PendingQuestion::TurnRules { .. })) {
        frame.next_open = Some("confirm_turn".to_string());
    }
}

/// The thing a call is about: a rule id, or the sites of a rule not made yet.
fn subject(call: &Call) -> String {
    match call {
        Call::AddRule { sites, apps, .. } => format!("new:{}", sites.iter().chain(apps).cloned().collect::<Vec<_>>().join(",")),
        other => other.rule_id().unwrap_or_default().to_string(),
    }
}

/// The name a left-out call is told by.
fn name_of(call: &Call, input: &TurnIn) -> String {
    match call {
        Call::AddRule { sites, apps, .. } => sites.iter().chain(apps).cloned().collect::<Vec<_>>().join(", "),
        other => input.snap().rule(other.rule_id().unwrap_or_default()).map_or_else(String::new, |view| view.name.clone()),
    }
}

/// Opens the draft or the question for the changes in `calls`; the reply is the app's own words.
pub fn run(calls: &[&Call], frame: &mut DialogueFrame, input: &TurnIn) -> String {
    let snap = input.snap();
    if snap.unreadable {
        return spec::say("errors.unreadable", &[]);
    }
    let Some(first) = calls.iter().find(|call| !matches!(call, Call::Show(_))) else { return String::new() };
    let mine = subject(first);
    let on_off = matches!(first, Call::Turn { .. });
    let same = |call: &&&Call| if on_off { matches!(***call, Call::Turn { .. }) } else { subject(call) == mine && !matches!(***call, Call::Turn { .. }) };
    let (these, rest): (Vec<&Call>, Vec<&Call>) = calls.iter().filter(|call| !matches!(call, Call::Show(_))).partition(|call| same(&call));
    let said = if on_off { turn_question(&these, frame, input) } else { draft(&these, frame, input) };
    let mut names: Vec<String> = Vec::new();
    for call in rest {
        let name = name_of(call, input);
        if !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
    }
    if names.is_empty() || frame.draft.is_none() && frame.edit.is_none() && frame.pending_question.is_none() {
        return said;
    }
    let left: Vec<String> = names.iter().map(|name| spec::say("staged.left_out", &[("name", name)])).collect();
    format!("{said} {}", left.join(" "))
}

/// One question for the on/off the calls ask for, naming the rules.
fn turn_question(calls: &[&Call], frame: &mut DialogueFrame, input: &TurnIn) -> String {
    let snap = input.snap();
    let on = matches!(calls.first(), Some(Call::Turn { on: true, .. }));
    let ids: Vec<String> = calls.iter().filter_map(|call| match call { Call::Turn { rule_id, on: this } if *this == on && snap.rule(rule_id).is_some() => Some(rule_id.clone()), _ => None }).collect();
    // A seal that holds a rule on is told at once, with no question.
    if let Some(view) = ids.iter().filter_map(|id| snap.rule(id)).find(|view| !on && view.enabled && holds(view)) {
        return sealed_reply(view, "seal.outcome_stays_on", &input.now);
    }
    let names: Vec<String> = ids.iter().filter_map(|id| snap.rule(id)).map(|view| view.name.clone()).collect();
    if ids.is_empty() {
        return spec::say("edit.rule_gone", &[]);
    }
    // Nothing would change: the app says how things are, with no question and no write.
    if ids.iter().all(|id| snap.rule(id).is_some_and(|view| view.enabled == on)) {
        return run_now(calls[0], frame, input);
    }
    frame.last_rule_id = ids.first().cloned();
    frame.pending_question = Some(PendingQuestion::TurnRules { rule_ids: ids, on });
    frame.model_asked = true;
    ask(frame, "confirm_turn", &[("state", if on { "on" } else { "off" }), ("names", &joined(&names))])
}

/// The draft for one subject: a new rule, a seal or delete question, or an edit card.
fn draft(calls: &[&Call], frame: &mut DialogueFrame, input: &TurnIn) -> String {
    let snap = input.snap();
    let Some(first) = calls.first() else { return String::new() };
    match first {
        Call::AddRule { sites, apps, when, name, penalty } => {
            let mut draft = new_draft(sites, apps, when, input);
            draft.name = name.clone();
            draft.penalty = penalty.filter(|_| !draft.apps.is_empty());
            draft.asked_by_model = true;
            if draft.is_complete() {
                return review_step::open(frame, draft);
            }
            draft.asked_by_model = false;
            apply_rule::apply(frame, draft, input.rules_path, &input.now)
        }
        Call::Delete { rule_id } => {
            frame.last_rule_id = Some(rule_id.clone());
            ask_delete(frame, "", &[], &snap, &input.now)
        }
        Call::SetSites { rule_id, sites, remove: true } if calls.len() == 1 && takes_all(rule_id, sites, &snap) => {
            frame.last_rule_id = Some(rule_id.clone());
            ask_delete(frame, "", &[], &snap, &input.now)
        }
        Call::Seal { rule_id } => {
            frame.last_rule_id = Some(rule_id.clone());
            ask_seal(frame, "", &[], &snap, &input.now)
        }
        Call::Pass { .. } | Call::Pomodoro { .. } => run_now(first, frame, input),
        _ => edit_card(calls, frame, input),
    }
}

/// The waiting (field, choice) of one edit call; None for a call that is not a plain change.
fn waiting(call: &Call, input: &TurnIn) -> Option<(String, String)> {
    Some(match call {
        Call::Rename { name, .. } => ("name".to_string(), name.trim().to_string()),
        Call::SetSites { sites, remove, .. } => ((if *remove { SITES_REMOVE } else { SITES_ADD }).to_string(), sites.join(",")),
        Call::SetSchedule { rule_id, when } => {
            let view = input.snap().rule(rule_id).cloned()?;
            let choice = match whole(when, &view, &input.now)? {
                When::Always => "always_on".to_string(),
                When::Minutes(minutes) => minutes_choice(minutes),
                When::Routine(days, window) => routine_choice(&days, &window),
                When::Part { .. } => return None,
            };
            ("schedule".to_string(), choice)
        }
        _ => return None,
    })
}

/// The rule's edit card with every change in `calls` waiting. A change the seal does not allow is
/// refused out loud and nothing is drafted.
fn edit_card(calls: &[&Call], frame: &mut DialogueFrame, input: &TurnIn) -> String {
    let Some(rule_id) = calls.first().and_then(|call| call.rule_id()).map(str::to_string) else { return spec::say("edit.rule_gone", &[]) };
    let Some(rule) = load_rules(input.rules_path).ok().and_then(|store| store.rules.into_iter().find(|rule| rule.id == rule_id)) else {
        return spec::say("edit.rule_gone", &[]);
    };
    let mut staged: Vec<(String, String)> = Vec::new();
    for call in calls.iter().filter(|call| !matches!(call, Call::Describe { .. })) {
        let Some((field, choice)) = waiting(call, input) else { return spec::say("edit.rule_gone", &[]) };
        let Some(edit) = staged_edits::to_edit(&field, &choice) else { return spec::say("edit.no_change_read", &[("name", &rule.name)]) };
        if staged_edits::refuses(&rule, &rule, &edit, input.rules_path, &input.now) == Some(true) {
            return spec::say("staged.refused", &[("field", &field), ("name", &rule.name)]);
        }
        staged.retain(|(known, _)| *known != field);
        staged.push((field, choice));
    }
    frame.edit = None;
    if let Some(Call::Describe { text, .. }) = calls.iter().find(|call| matches!(call, Call::Describe { .. })) {
        let said = description_edit::stage_from_model(frame, &rule, text, input);
        if frame.edit.is_none() {
            return said;
        }
    }
    let described = frame.edit.take().map(|mode| mode.staged).unwrap_or_default();
    let all = described.into_iter().chain(staged).collect();
    frame.edit = Some(EditMode { rule_id: rule.id.clone(), field: None, staged: all, by_model: true });
    frame.last_rule_id = Some(rule.id.clone());
    staged_edits::open(frame, &rule, input.rules_path, &input.now);
    spec::say("staged.waiting", &[("name", &rule.name)])
}
