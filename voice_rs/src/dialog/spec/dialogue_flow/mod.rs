//! The open question of a thread and the answer steps for the guided target flow. `ask` opens a
//! node: the frame remembers it, and the turn's reply becomes `open` once it is spoken. `answer`
//! reads what the user said or tapped for the open node and moves to the node it leads to.

#[path = "true_ladder/add_pass.rs"]
pub(crate) mod add_pass;
#[path = "app_discovery/app_pick.rs"]
mod app_pick;
#[path = "true_ladder/kind_answer.rs"]
mod kind_answer;
#[path = "true_ladder/ladder.rs"]
pub mod ladder;
mod schedule_answer;
mod target_answer;
pub mod text_turn;
#[path = "true_ladder/value_parse.rs"]
pub(crate) mod value_parse;
#[path = "../../rule_form/guided_finish.rs"]
pub(crate) mod guided_finish;

use crate::dialog::actions::turn_steps::TurnIn;
use crate::dialog::actions::DialogueFrame;
use crate::dialog::rule_draft::RuleDraft;
use crate::dialog::block_step::{is_no, plain};
use crate::dialog::model_calls::waiting_state;
use crate::dialog::rule_form::{review_step, shortcut};
use crate::dialog::spec;

/// The nodes this flow answers itself.
const GUIDED: &[&str] = &[
    "ask_target_kind", "ask_app_kind", "ask_website_kind", "ask_device_action", "pick_site", "pick_app", "pick_topic",
    "speak_custom", "ask_which_app", "ask_schedule", "ask_time_kind", "ask_one_time_length", "ask_routine_hours", "ask_usage_kind",
    "ask_time_limit", "ask_session_limit", "ask_pass_kind", "rule_applied", "ask_term", "ask_pomodoro", "ask_time_period",
    "ask_session_period", "ask_time_limit_weekly", "ask_time_limit_monthly", "ask_session_limit_weekly",
    "ask_session_limit_monthly", "ask_limit_sharing", "ask_penalty", "ask_rule_name", "review_rule",
];

/// The picked targets are in: continue the guided flow as after a typed answer.
pub(crate) fn finish_pick(frame: &mut DialogueFrame, draft: RuleDraft, input: &TurnIn) -> String {
    target_answer::finish(frame, draft, input, false)
}

/// Opens `node` and returns its words.
pub fn ask(frame: &mut DialogueFrame, node: &str, slots: &[(&str, &str)]) -> String {
    frame.next_open = Some(node.to_string());
    if node == "ask_rule_name" {
        frame.offered_name = slots.iter().find(|(slot, _)| *slot == "default").map(|(_, name)| name.to_string());
    }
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
pub(crate) fn draft_of(frame: &mut DialogueFrame) -> RuleDraft {
    frame.draft.take().filter(|draft| !draft.is_applied()).unwrap_or_default()
}

/// Words that open a whole new request, never an answer to the open question.
const COMMANDS: &[&str] = &["block", "unblock", "change", "make", "add", "remove", "delete", "turn", "undo", "seal", "set", "extend", "shorten"];

/// True when the sentence begins like a fresh command, so the usual routing must see it.
fn starts_command(said: &str) -> bool {
    said.split_whitespace().next().is_some_and(|word| COMMANDS.contains(&word))
}

/// True when the message, as it was said, asks something ("now what is a pass", "can I pick two
/// apps") rather than answering the open question. "How about an hour" is still an answer.
pub(crate) fn is_question(text: &str) -> bool {
    crate::dialog::block_step::asks(text)
}

/// True when the message is a question for the open node `node_id` and not one of its answers:
/// a button's own words win, a tap or a typed field is never one, and at the name question only a
/// question mark, four or more words, or three that ask about a Leko word ("whats a seal") make
/// it one, so "What Now" can still be a name.
fn asks_at(frame: &DialogueFrame, node_id: &str, text: &str) -> bool {
    let option = spec::node(node_id).is_some_and(|node| spec::only_an_option(&node, text));
    let count = plain(text).split(' ').count();
    let named = node_id != "ask_rule_name" || text.contains('?') || count >= 4 || (count == 3 && crate::dialog::term_help::asks_term(text));
    !frame.from_footer && !option && named && node_id != "ask_term" && is_question(text)
}

/// Before routing: the answer to the open guided node, or None when the sentence is not one.
/// A question goes on to the usual help, and the open question stays open for the next turn.
pub fn answer(frame: &mut DialogueFrame, input: &TurnIn) -> Option<String> {
    if (frame.open.is_some() || frame.is_open()) && crate::dialog::block_step::explicit_cancel(input.text) {
        frame.cancel_waiting();
        return Some(spec::say("general.cancel", &[]));
    }
    let asked = frame.open.clone().is_some_and(|node| asks_at(frame, &node, input.text));
    if matches!(frame.pending_question, Some(crate::dialog::actions::PendingQuestion::SelectSeal { .. })) {
        if asked {
            // A question about the seals picks none of them: the choice waits.
            return waiting_state::keep_for_question(frame, input);
        }
        let question = frame.pending_question.take().expect("seal selection");
        return Some(crate::dialog::actions::confirm_steps::answer_seal_selection(frame, question, input));
    }
    let node_id = frame.open.clone().filter(|id| is_guided(id))?;
    // "no pass, no seal" refuses them: the words leave the sentence, so no step below takes
    // "pass" or "seal" for a command. A name, a pass kind and a term are read as they were said.
    let (kept, refused) = shortcut::without_refusals(input.text);
    let cleaned = shortcut::with_text(input, &kept);
    let input = if matches!(node_id.as_str(), "ask_rule_name" | "ask_pass_kind" | "ask_term") { input } else { &cleaned };
    let said = plain(input.text);
    if refused && said.is_empty() {
        // Only a refusal: nothing is added, and the open question or card still waits.
        frame.next_open = Some(node_id);
        return Some(spec::say("general.refused_extra", &[]));
    }
    if asked {
        // The question or card waits, with what it showed. A Leko word in it is explained and
        // never read as a command; any other question goes on to the usual help, which may
        // answer it and change nothing.
        return waiting_state::keep_for_question(frame, input);
    }
    if node_id == "review_rule" {
        return review_step::answer(frame, &said, input);
    }
    if node_id == "rule_applied" {
        // "Seal" and "pass" act in a short command only, never from inside a sentence.
        let about = said.split(' ').any(|word| matches!(word, "seal" | "pass" | "passes"));
        if about && !review_step::short_command(&said) {
            if starts_command(&said) {
                // A whole new request ("add a seal to my other rule") goes to the usual routing.
                return None;
            }
            // The card waits and the turn changes nothing, whatever the usual routing reads.
            frame.asked_here = true;
            waiting_state::keep(frame);
            return None;
        }
        if matches!(said.as_str(), "add seal" | "add a seal") {
            return Some(crate::dialog::actions::confirm_steps::after_setup_seal(frame, input));
        }
        if said.split_whitespace().any(|word| word == "seal") {
            return Some(crate::dialog::actions::confirm_steps::ask_seal(frame, "", &[], &input.snap(), &input.now));
        }
        return add_pass::offer(frame, &said);
    }
    if is_no(&said) {
        frame.open = None;
        frame.draft = None;
        frame.misses = 0;
        return Some(spec::say("general.cancel", &[]));
    }
    // "seal" and "pass" are command words too, so the terms question is answered first.
    if node_id == "ask_term" {
        return term_pick(frame, input, &said);
    }
    // Any other words at the name question are the name, even ones that start like a command.
    if node_id == "ask_rule_name" {
        return guided_finish::answer(frame, &node_id, input);
    }
    if starts_command(&said) {
        return None;
    }
    let reply = match node_id.as_str() {
        "ask_target_kind" | "ask_app_kind" | "ask_website_kind" | "ask_device_action" => kind_answer::answer(frame, &node_id, input),
        "ask_pass_kind" => add_pass::answer(frame, input),
        "ask_which_app" => app_pick::which(frame, input),
        "pick_site" | "pick_app" | "pick_topic" | "speak_custom" => target_answer::answer(frame, &node_id, input),
        "ask_penalty" | "ask_limit_sharing" => guided_finish::answer(frame, &node_id, input),
        _ => schedule_answer::answer(frame, &node_id, input),
    };
    if reply.is_some() {
        frame.misses = 0;
    }
    reply
}

/// The answer to the terms question: the picked term's definition. Another term question goes
/// on to the usual help; anything else asks once more.
fn term_pick(frame: &mut DialogueFrame, input: &TurnIn, said: &str) -> Option<String> {
    use crate::dialog::term_help::{explain, terms};
    let node = spec::node("ask_term")?;
    let Some(term) = ladder::choose(&node, "ask_term", input.text, 3).and_then(|id| terms::by_id(&id)) else {
        if explain::asked(said).is_some() {
            frame.open = None;
            return None;
        }
        return miss(frame, "ask_term", &[]);
    };
    frame.open = None;
    frame.misses = 0;
    Some(explain::explain(term))
}

/// The slots `ask_schedule` needs for `draft`.
pub(crate) fn target_slot(draft: &RuleDraft) -> String {
    crate::dialog::actions::apply_rule::draft_targets(draft)
}
