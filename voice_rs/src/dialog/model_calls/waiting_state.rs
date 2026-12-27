//! The question or card the app waits on while a cloud model is picked. The model reads every
//! message there; the app reads a message itself only when the whole of it is a tap, the exact
//! words of a button that is shown, a plain yes, no or cancel, or "undo". Nothing here changes a rule.

use serde_json::{json, Value};

use crate::dialog::actions::confirm_steps::seal_words_only;
use crate::dialog::actions::{DialogueFrame, PendingQuestion};
use crate::dialog::block_step::{explicit_cancel, is_no, is_yes, plain};
use crate::dialog::spec;
use crate::dialog::spec::dialogue_flow::is_guided;
use crate::turn_context::TurnContext;

/// The questions of the form that belong to a rule that is saved already.
const AFTER_SAVE: [&str; 2] = ["ask_pass_kind", "rule_applied"];
/// The name a model is told for the choice of a seal kind; it is shown under the saved-rule card.
pub const SEAL_CHOICE: &str = "seal_choice";
/// The kinds the seal choice offers, in the app's own words.
const SEAL_KINDS: [&str; 3] = ["Countdown Seal", "Queued Delay Seal", "Active Schedule Seal"];

/// One waiting question or card.
#[derive(Debug, Clone, PartialEq)]
pub struct Waiting {
    /// The name a model is told: the open node, or `SEAL_CHOICE`.
    pub id: String,
    /// The node whose buttons are shown.
    pub node: String,
    /// True while a new rule is being made and is not saved.
    pub making: bool,
    /// True for a step only the user finishes: a seal or a delete.
    pub user_only: bool,
}

/// What waits, or None when nothing does that a cloud model hears: an edit card and a card or
/// question a model made keep their own readers.
pub fn of(frame: &DialogueFrame) -> Option<Waiting> {
    let node = frame.open.clone()?;
    let by_model = frame.model_asked || frame.draft.as_ref().is_some_and(|draft| draft.asked_by_model && !draft.is_applied());
    if frame.edit.is_some() || by_model {
        return None;
    }
    let waiting = |id: &str, making: bool, user_only: bool| Waiting { id: id.to_string(), node: node.clone(), making, user_only };
    match &frame.pending_question {
        Some(PendingQuestion::SelectSeal { .. }) => Some(waiting(SEAL_CHOICE, false, true)),
        Some(PendingQuestion::Seal { .. } | PendingQuestion::Delete { .. } | PendingQuestion::DeleteAll { .. }) => Some(waiting(&node, false, true)),
        Some(_) => None,
        None if is_guided(&node) && node != "ask_term" => Some(waiting(&node, !AFTER_SAVE.contains(&node.as_str()), false)),
        None => None,
    }
}

/// True when the app reads the whole message itself.
pub fn reads_itself(ctx: &TurnContext, waiting: &Waiting, text: &str) -> bool {
    let said = plain(text);
    let plain_yes = is_yes(&said) || matches!(said.as_str(), "ok" | "okay");
    if ctx.dialog.frame.from_footer || said.is_empty() || said == "undo" || plain_yes || is_no(&said) || explicit_cancel(text) {
        return true;
    }
    if spec::node(&waiting.node).is_some_and(|node| spec::only_an_option(&node, text)) {
        return true;
    }
    if waiting.id == SEAL_CHOICE && seal_words_only(&said) {
        return true;
    }
    // The delete button carries the rule's name, which the card of the last reply holds.
    let card = ctx.dialog.frame.shown_card.as_ref();
    let delete = card.and_then(|card| card["delete_confirm"]["name"].as_str()).map(|name| plain(&spec::say("card.delete_chip", &[("name", name)])));
    if waiting.node == "confirm_delete" && delete.as_deref() == Some(said.as_str()) {
        return true;
    }
    // The buttons that are filled in when shown: an app, a tab, the numbered name.
    let footer = crate::conversation::footer_of(ctx);
    let shown = |option: &Value| ["label", "says"].iter().any(|key| option[*key].as_str().is_some_and(|words| plain(words) == said));
    footer["options"].as_array().is_some_and(|options| options.iter().any(shown))
}

/// What a model is told about the waiting state: its name and the names of its buttons. A button
/// that is filled in when shown (a tab, an app) is sent as the form writes it, never filled in.
pub fn told(waiting: &Waiting) -> Value {
    let buttons: Vec<String> = if waiting.id == SEAL_CHOICE {
        SEAL_KINDS.iter().map(|kind| kind.to_string()).collect()
    } else {
        spec::node(&waiting.node).map(|node| node.options.into_iter().map(|option| option.label).collect()).unwrap_or_default()
    };
    json!({"id": waiting.id, "buttons": buttons})
}

/// After words that were no answer: the same question or card waits on, with the card it showed.
pub fn keep(frame: &mut DialogueFrame) {
    frame.next_open = frame.open.clone();
    show_again(frame);
}

/// The card of the last reply shows again, unless the reply has a card of its own or the
/// "Continue rule setup" button stands in for the question.
fn show_again(frame: &mut DialogueFrame) {
    if frame.payload.is_none() && frame.next_open.as_deref() != Some("resume_setup") {
        frame.payload = frame.shown_card.clone();
    }
}

/// A question asked at a form question or card: it waits on, and the turn may change nothing.
/// A question about what a Leko word means is answered here; None leaves it to the usual help.
pub fn keep_for_question(frame: &mut DialogueFrame, input: &crate::dialog::actions::turn_steps::TurnIn) -> Option<String> {
    use crate::dialog::term_help;
    frame.asked_here = true;
    frame.next_open = frame.open.clone();
    let reply = term_help::asks_term(input.text).then(|| term_help::meanings(frame, input)).flatten();
    show_again(frame);
    reply
}

/// After the usual help answered such a question: the rule so far and what waits are as `held`
/// had them, whatever the help opened or dropped. The help's own card, if it showed one, stays.
pub fn put_back(frame: &mut DialogueFrame, held: DialogueFrame) {
    frame.draft = held.draft;
    frame.pending_question = held.pending_question;
    frame.open = held.open;
    if frame.next_open.as_deref() != Some("resume_setup") {
        keep(frame);
    }
}
