//! A jump back from the review card: one step of the unsaved draft is cleared and asked again,
//! the other answers stay, and the draft returns to review once that step is answered. It needs no
//! rule id and no rules file, because nothing is saved yet.

use std::path::Path;

use crate::dialog::actions::apply_rule::{default_name, draft_targets, suggested_name};
use crate::dialog::actions::DialogueFrame;
use crate::dialog::rule_draft::RuleDraft;
use crate::dialog::spec::dialogue_flow::guided_finish::preview_id;
use crate::dialog::spec::dialogue_flow::ask;

/// Clears the answers of `field`; false when the field cannot be asked again.
fn clear(draft: &mut RuleDraft, field: &str) -> bool {
    match field {
        "target" => {
            draft.sites.clear();
            draft.apps.clear();
            draft.packs.clear();
            draft.topics.clear();
            draft.device = None;
            draft.allow_only = false;
        }
        "schedule" => {
            draft.minutes = None;
            draft.until = None;
            draft.always_on = false;
            draft.pomodoro = false;
            draft.routine = None;
            draft.usage = None;
            draft.pomodoro_cycle = None;
        }
        "penalty" if !draft.apps.is_empty() => draft.penalty = None,
        "name" => draft.name = None,
        _ => return false,
    }
    true
}

/// Asks `field` of the open draft again and returns the question; None when there is no unsaved
/// draft or the field is not a step.
pub fn run(frame: &mut DialogueFrame, field: &str, rules_path: &Path) -> Option<String> {
    let mut draft = frame.draft.take().filter(|draft| !draft.is_applied())?;
    if !clear(&mut draft, field) {
        frame.draft = Some(draft);
        return None;
    }
    draft.returning = true;
    draft.reopened = ["target", "schedule", "penalty"].into_iter().find(|step| *step == field).or(Some("name"));
    let target = draft_targets(&draft);
    let (suggested, default) = (suggested_name(&draft), default_name(&preview_id(rules_path)));
    frame.draft = Some(draft);
    frame.misses = 0;
    frame.pending_question = None;
    Some(match field {
        "target" => ask(frame, "ask_target_kind", &[]),
        "schedule" => ask(frame, "ask_schedule", &[("target", &target)]),
        "penalty" => ask(frame, "ask_penalty", &[("target", &target)]),
        _ => ask(frame, "ask_rule_name", &[("suggested", &suggested), ("default", &default)]),
    })
}
