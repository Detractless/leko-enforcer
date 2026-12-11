//! The open question of a thread and the answer steps for the guided target flow. `ask` opens a
//! node: the frame remembers it, and the turn's reply becomes `open` once it is spoken. `answer`
//! reads what the user said or tapped for the open node and moves to the node it leads to.

mod schedule_answer;
mod target_answer;
pub mod text_turn;

use super::pick_option;
use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::block_draft::BlockDraft;
use crate::dialog::block_step::{is_no, plain};
use crate::dialog::spec;

/// The nodes this flow answers itself.
const GUIDED: &[&str] = &["ask_target_kind", "pick_site", "pick_app", "pick_pack", "speak_custom", "ask_schedule"];

/// Opens `node` and returns its words.
pub fn ask(frame: &mut DialogueFrame, node: &str, slots: &[(&str, &str)]) -> String {
    frame.next_open = Some(node.to_string());
    spec::node_say(node, slots)
}

/// True when `node` is one this flow answers.
pub fn is_guided(node: &str) -> bool {
    GUIDED.contains(&node)
}

/// Asks the open node again once; the second miss gives up so the usual routing can run.
fn miss(frame: &mut DialogueFrame, node: &str, slots: &[(&str, &str)]) -> Option<String> {
    if frame.misses >= 1 {
        frame.misses = 0;
        frame.open = None;
        return None;
    }
    frame.misses += 1;
    Some(ask(frame, node, slots))
}

/// The draft the guided answers fill in.
pub(crate) fn draft_of(frame: &mut DialogueFrame) -> BlockDraft {
    frame.draft.take().filter(|draft| !draft.is_applied()).unwrap_or_default()
}

/// Words that open a whole new request, never an answer to the open question.
const COMMANDS: &[&str] = &["block", "unblock", "change", "make", "add", "remove", "delete", "turn", "undo", "seal", "set", "extend", "shorten"];

/// True when the sentence begins like a fresh command, so the usual routing must see it.
fn starts_command(said: &str) -> bool {
    said.split_whitespace().next().is_some_and(|word| COMMANDS.contains(&word))
}

/// Before routing: the answer to the open guided node, or None when the sentence is not one.
pub fn answer(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    let node_id = frame.open.clone().filter(|id| is_guided(id))?;
    let said = plain(input.text);
    if is_no(&said) {
        frame.open = None;
        frame.draft = None;
        frame.misses = 0;
        return Some(spec::say("general.cancel", &[]));
    }
    if starts_command(&said) {
        return None;
    }
    let reply = match node_id.as_str() {
        "ask_target_kind" => kind_answer(frame, input),
        "ask_schedule" => schedule_answer::answer(frame, input),
        _ => target_answer::answer(frame, &node_id, input),
    };
    if reply.is_some() {
        frame.misses = 0;
    }
    reply
}

/// "A website", "an app", "a policy pack" or "a custom rule".
fn kind_answer(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    let node = spec::node("ask_target_kind")?;
    let Some(next) = pick_option(&node, input.text).and_then(|option| option.next.clone()) else {
        if target_answer::names_target(input) {
            return None;
        }
        return miss(frame, "ask_target_kind", &[]);
    };
    let draft = draft_of(frame);
    frame.draft = Some(draft);
    Some(ask(frame, &next, &[]))
}

/// The slots `ask_schedule` needs for `draft`.
pub(crate) fn target_slot(draft: &BlockDraft) -> String {
    crate::dialog::actions::apply_block::draft_targets(draft)
}
