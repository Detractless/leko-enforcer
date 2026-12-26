//! The pill's actions on a rule card: a `jump_field` pick on the Rule Form and an `edit`, `rename`,
//! `toggle` or `delete` pick on a row of the rules table. An action names its rule by id, so it can
//! never touch another rule; anything malformed, unknown or for a rule that is gone changes nothing.

use std::path::Path;

use super::super::footer::line::FooterLine;
use crate::dialog::actions::confirm_steps;
use crate::dialog::actions::setup_answers::rule_list;
use crate::dialog::model_calls::show_run;
use crate::dialog::rule_edit::read_edit::Edit;
use crate::dialog::rule_edit::{edit_turn, staged_edits};
use crate::dialog::rule_form::{draft_jump, payload};
use serde_json::Value;
use crate::dialog::setup::snapshot;
use crate::dialog::spec::{self, dialogue_flow::ask};
use crate::dialog::usage_answers::card_picks as usage_card_picks;
use crate::playbook::turn_log::TurnLog;
use crate::replies::VoiceTurnResult;
use crate::seal_gate::load_rules;
use crate::turn_context::TurnContext;

/// One valid action of a rule card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Change one field of the rule being edited or just made.
    Jump(&'static str),
    /// A table row action on the rule with this id. `show` opens the rule's own card and `switch`
    /// is the toggle on that card.
    Row(&'static str, String),
    /// The way back from a rule's card to the rules table.
    List,
    /// Stage one change on the edit card: the field and the choice.
    Set(String, String),
    /// A pick on the usage card: the field it sets and the value.
    Usage(&'static str, String),
}

/// True for the nodes a card sends its actions on.
pub fn is_card_node(node: &str) -> bool {
    node == "rule_form" || node == "rules_table" || node == "rule_card" || node == "usage_card"
}

/// A pick on the card of one rule: `list` goes back to the rules table, edit and delete act as
/// they do on a table row, and its switch is answered with the same card.
fn rule_card_action(id: &str) -> Option<Action> {
    if id == "list" {
        return Some(Action::List);
    }
    let (verb, rule_id) = payload::row_action(id)?;
    let verb = match verb {
        "toggle" => "switch",
        "edit" | "delete" => verb,
        _ => return None,
    };
    Some(Action::Row(verb, rule_id.to_string()))
}

/// The action of a footer line; None for any other line, an unknown field or a malformed id.
pub fn parse(line: &FooterLine) -> Option<Action> {
    let FooterLine::Pick { node, id } = line else { return None };
    match node.as_str() {
        "rule_form" => payload::jump_field(id)
            .map(Action::Jump)
            .or_else(|| staged_edits::parse_set(id).map(|(field, choice)| Action::Set(field, choice))),
        "rules_table" => payload::row_action(id).map(|(action, rule_id)| Action::Row(action, rule_id.to_string())),
        "rule_card" => rule_card_action(id),
        "usage_card" => usage_card_picks::parse(id).map(|(field, value)| Action::Usage(field, value)),
        _ => None,
    }
}

/// True for a pick that answers in place when it lands: a toggle, a staged edit or a usage flip.
/// Its turn opens no question bubble, so the card it changes stays on screen.
pub fn answers_in_place(line: &FooterLine) -> bool {
    matches!(parse(line), Some(Action::Row("toggle" | "switch", _) | Action::Set(..) | Action::Usage(..)))
}

/// The short words the user's bubble shows for `action`.
pub fn words(action: &Action) -> String {
    match action {
        Action::Jump(field) => format!("Change the {field}"),
        Action::List => "show rules".to_string(),
        Action::Row(verb, rule_id) => format!("{} {}", if *verb == "switch" { "toggle" } else { verb }, rule_id.replace("rule-", "rule ")),
        Action::Set(field, choice) => format!("Set {field} to {}", choice.replace('_', " ")),
        Action::Usage(field, value) => format!("Show {field} {value}"),
    }
}

/// The turn of a pick that is not about a saved rule: a jump on an unsaved draft re-asks one step,
/// a staged pick on the edit card stages it. None when `action` is about a saved rule.
fn card_reply(ctx: &mut TurnContext, action: &Action, rules_path: &Path) -> Option<Option<String>> {
    let now = ctx.clock.proof_now();
    let frame = &mut ctx.dialog.frame;
    match action {
        Action::Usage(field, value) => Some(usage_card_picks::switch(frame, field, value).then(String::new)),
        Action::List => Some(Some(rule_list(frame, &snapshot(rules_path, &ctx.apps, &now)))),
        Action::Jump(field) if frame.edit.is_none() && frame.draft.as_ref().is_some_and(|d| !d.is_applied()) => {
            Some(draft_jump::run(frame, field, rules_path))
        }
        Action::Set(field, choice) => Some(frame.edit.is_some().then(|| staged_edits::stage(frame, field, choice, rules_path, &now))),
        _ => None,
    }
}

/// True when the held payload answers in place: the card changes and nothing is said.
fn is_in_place(ctx: &TurnContext) -> bool {
    ctx.dialog.frame.payload.as_ref().is_some_and(|held| held["in_place"] == true)
}

fn reply_for(ctx: &mut TurnContext, action: &Action, rules_path: &Path) -> Option<String> {
    if let Some(reply) = card_reply(ctx, action, rules_path) {
        return reply;
    }
    let now = ctx.clock.proof_now();
    let store = load_rules(rules_path).ok()?;
    let frame_rule = ctx.dialog.frame.edit.as_ref().map(|mode| mode.rule_id.clone()).or_else(|| ctx.dialog.frame.last_rule_id.clone());
    let (rule_id, verb) = match action {
        Action::Jump(field) => (frame_rule?, *field),
        Action::Row(verb, rule_id) => (rule_id.clone(), *verb),
        Action::Set(..) | Action::Usage(..) | Action::List => return None,
    };
    let Some(rule) = store.rules.iter().find(|rule| rule.id == rule_id) else {
        return matches!(action, Action::Row(..)).then(|| spec::say("edit.row_gone", &[]));
    };
    let enabled = rule.enabled;
    let frame = &mut ctx.dialog.frame;
    let snap = || snapshot(rules_path, &ctx.apps, &now);
    Some(match verb {
        "pass" => {
            frame.last_rule_id = Some(rule_id);
            ask(frame, "ask_pass_kind", &[])
        }
        "seal" => {
            frame.last_rule_id = Some(rule_id);
            confirm_steps::ask_seal(frame, "", &[], &snap(), &now)
        }
        "delete" => {
            frame.last_rule_id = Some(rule_id);
            confirm_steps::ask_delete(frame, "", &[], &snap(), &now)
        }
        "edit" => edit_turn::start(frame, &rule_id, None, rules_path, &now),
        "rename" => edit_turn::start(frame, &rule_id, Some("name"), rules_path, &now),
        "show" => show_run::rule_card(frame, &snap(), &rule_id, rules_path).unwrap_or_else(|| spec::say("edit.row_gone", &[])),
        "toggle" | "switch" => {
            let applied = edit_turn::apply_to(&rule_id, &Edit::Enabled(!enabled), rules_path, &now);
            frame.last_rule_id = Some(rule_id.clone());
            let after = load_rules(rules_path).ok();
            let changed = after.as_ref().and_then(|s| s.rules.iter().find(|r| r.id == rule_id)).is_some_and(|r| r.enabled != enabled);
            let current = snap();
            if verb == "switch" {
                // The switch on a rule's own card is answered with that card, never the table.
                show_run::rule_card(frame, &current, &rule_id, rules_path);
            } else if let Some(after) = after {
                let locked: Vec<bool> = after.rules.iter().map(|r| current.rule(&r.id).is_some_and(|view| view.sealed_now)).collect();
                let table = payload::rules_table_gated(&after.rules, &locked);
                frame.payload = Some(crate::dialog::rule_form::description_entry::add_to_table(table, &after.rules, &current.descriptions));
            }
            // A toggle that landed answers in place; one the seal refused is a new, spoken turn.
            if let Some(card) = frame.payload.as_mut() {
                card["in_place"] = Value::from(changed);
            }
            if changed { String::new() } else { applied.result.reply }
        }
        field => edit_turn::start(frame, &rule_id, Some(field), rules_path, &now),
    })
}

/// Runs `action` as one turn. None when it names no rule it can act on (a jump with no rule open).
pub fn run(ctx: &mut TurnContext, action: &Action, rules_path: &Path, decision_log_path: &Path) -> Option<VoiceTurnResult> {
    let now = ctx.clock.instant();
    ctx.expire_if_needed(now);
    let log = TurnLog::start(ctx, decision_log_path);
    ctx.dialog.frame.payload = None;
    let reply = reply_for(ctx, action, rules_path);
    let said = words(action);
    let silent = is_in_place(ctx);
    let res = reply.map(|speech| VoiceTurnResult {
        predicted: "rule_action".to_string(),
        speech: (!silent).then_some(speech),
        draft_preserved: silent,
    });
    let ts_ms = ctx.clock.proof_now().moment.utc.timestamp_millis();
    log.finish(decision_log_path, ts_ms, &said, res.as_ref());
    let res = res?;
    if silent {
        // The card changed in place: the open question, the timer and the thread stay as they were.
        return Some(res);
    }
    ctx.dialog.note_turn(&said, res.speech.as_deref());
    let asked = ctx.dialog.frame.next_open.take();
    crate::dialog::candidates::settle(&mut ctx.dialog.frame, asked, rules_path, &ctx.apps);
    if let Some(speech) = res.speech.as_deref() {
        let now = ctx.clock.instant();
        ctx.note_reply(speech, now);
    }
    Some(res)
}
