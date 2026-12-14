//! The pill's actions on a rule card: a `jump_field` pick on the Rule Form and an `edit`, `rename`,
//! `toggle` or `delete` pick on a row of the rules table. An action names its rule by id, so it can
//! never touch another rule; anything malformed, unknown or for a rule that is gone changes nothing.

use std::path::Path;

use super::super::footer::line::FooterLine;
use crate::dialog::actions::confirm_steps;
use crate::dialog::rule_edit::edit_turn;
use crate::dialog::rule_edit::read_edit::Edit;
use crate::dialog::rule_form::payload;
use crate::dialog::setup::snapshot;
use crate::dialog::spec::{self, dialogue_flow::ask};
use crate::playbook::turn_log::TurnLog;
use crate::replies::VoiceTurnResult;
use crate::seal_gate::load_rules;
use crate::turn_context::TurnContext;

/// One valid action of a rule card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Change one field of the rule being edited or just made.
    Jump(&'static str),
    /// A table row action on the rule with this id.
    Row(&'static str, String),
}

/// True for the two nodes a rule card sends its actions on.
pub fn is_card_node(node: &str) -> bool {
    node == "rule_form" || node == "rules_table"
}

/// The action of a footer line; None for any other line, an unknown field or a malformed id.
pub fn parse(line: &FooterLine) -> Option<Action> {
    let FooterLine::Pick { node, id } = line else { return None };
    match node.as_str() {
        "rule_form" => payload::jump_field(id).map(Action::Jump),
        "rules_table" => payload::row_action(id).map(|(action, rule_id)| Action::Row(action, rule_id.to_string())),
        _ => None,
    }
}

/// The short words the user's bubble shows for `action`.
pub fn words(action: &Action) -> String {
    match action {
        Action::Jump(field) => format!("Change the {field}"),
        Action::Row(verb, rule_id) => format!("{verb} {}", rule_id.replace("rule-", "rule ")),
    }
}

fn reply_for(ctx: &mut TurnContext, action: &Action, rules_path: &Path) -> Option<String> {
    let now = ctx.clock.proof_now();
    let store = load_rules(rules_path).ok()?;
    let frame_rule = ctx.dialog.frame.edit.as_ref().map(|mode| mode.rule_id.clone()).or_else(|| ctx.dialog.frame.last_rule_id.clone());
    let (rule_id, verb) = match action {
        Action::Jump(field) => (frame_rule?, *field),
        Action::Row(verb, rule_id) => (rule_id.clone(), *verb),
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
        "edit" => edit_turn::start(frame, &rule_id, None, rules_path),
        "rename" => edit_turn::start(frame, &rule_id, Some("name"), rules_path),
        "toggle" => {
            let applied = edit_turn::apply_to(&rule_id, &Edit::Enabled(!enabled), rules_path, &now);
            frame.last_rule_id = Some(rule_id);
            if let Ok(after) = load_rules(rules_path) {
                frame.payload = Some(payload::rules_table(&after.rules));
            }
            applied.result.reply
        }
        field => edit_turn::start(frame, &rule_id, Some(field), rules_path),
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
    let res = reply.map(|speech| VoiceTurnResult { predicted: "rule_action".to_string(), speech: Some(speech), draft_preserved: false });
    let ts_ms = ctx.clock.proof_now().moment.utc.timestamp_millis();
    log.finish(decision_log_path, ts_ms, &said, res.as_ref());
    let res = res?;
    ctx.dialog.note_turn(&said, res.speech.as_deref());
    let asked = ctx.dialog.frame.next_open.take();
    crate::dialog::candidates::settle(&mut ctx.dialog.frame, asked, rules_path);
    if let Some(speech) = res.speech.as_deref() {
        let now = ctx.clock.instant();
        ctx.note_reply(speech, now);
    }
    Some(res)
}
