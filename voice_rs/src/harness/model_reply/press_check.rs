//! One `press` in a model's reply, checked against the buttons that are shown. A press that passes
//! gives the words a tap on that button sends, so the app runs the very code a tap runs. Nothing
//! is changed here. A model never presses the last step of a seal or a delete: those are the user's.

use serde_json::Value;

use super::Call;
use crate::conversation::footer::line::spoken_words;
use crate::dialog::block_step::plain;
use crate::dialog::model_calls::waiting_state;
use crate::dialog::spec;
use crate::turn_context::TurnContext;

/// The line for a press that is not carried out.
const REFUSED: &str = "errors.press_refused";
/// The line for a step only the user finishes.
const YOURS: &str = "errors.press_yours";

/// None when the reply holds no press. Else the first press: the words of its button, or the line
/// that says why nothing was pressed. A second press in the same reply is never run.
pub fn read(ctx: &TurnContext, calls: &[Call]) -> Option<Result<String, String>> {
    let button = calls.iter().find_map(|call| match call {
        Call::Press { button } => Some(button.as_str()),
        _ => None,
    })?;
    let refuse = |key: &str| Some(Err(spec::say(key, &[])));
    let Some(waiting) = waiting_state::of(&ctx.dialog.frame) else { return refuse(REFUSED) };
    if waiting.user_only {
        return refuse(YOURS);
    }
    // A press beside another change is not run: one reply does one thing to the card.
    if calls.iter().any(|call| !call.reads() && !matches!(call, Call::Press { .. })) {
        return refuse(REFUSED);
    }
    let footer = crate::conversation::footer_of(ctx);
    let wanted = plain(button);
    // The model is told a button's name as the form writes it; on screen it may be filled in.
    let written = spec::node(&waiting.node).and_then(|node| node.options.into_iter().find(|option| plain(&option.label) == wanted)).map(|option| option.id);
    let named = |option: &&Value| {
        let id = option["id"].as_str();
        option["label"].as_str().is_some_and(|label| plain(label) == wanted) || id == Some(button) || (id.is_some() && id == written.as_deref())
    };
    let shown = footer["options"].as_array().filter(|_| !wanted.is_empty()).and_then(|options| options.iter().find(named));
    match shown.and_then(|option| option["id"].as_str()).and_then(|id| spoken_words(&footer, &waiting.node, id)) {
        Some(words) => Some(Ok(words)),
        None => refuse(REFUSED),
    }
}
