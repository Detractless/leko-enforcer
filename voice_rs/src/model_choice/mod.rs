//! The model picked in the chat bar: which tool decides each message, the saved choice and the
//! tools that are set up. The main loop makes one call for every word the bar sends that is about
//! the mute choice or the model.

pub mod add_model;
pub mod chosen_model;
pub mod downloads;
pub mod local_runner;
pub mod model_actions;
pub mod model_list;
pub mod model_setup;
pub mod model_tools;
pub mod model_turn;
pub mod picked_model;
pub mod removal;

use std::path::Path;
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::conversation::{time_style, Conversation};
use crate::settings_exit::app_exit::BarSink;
use crate::ui_bridge::TurnRunner;

/// True for the words `apply` handles.
pub fn is_word(word: &str) -> bool {
    matches!(word, "mute_on" | "mute_off" | "app_exit") || word.starts_with("model_") || model_actions::is_action(word) || downloads::is_word(word) || time_style::is_word(word)
}

/// A `model_<name>` word. One of the four built-in names is picked as before; any other id is
/// picked only when it is a ready listed model. A word that picks nothing changes nothing and
/// returns its one line.
pub fn pick_word(word: &str, pill_config: &Path) -> Result<(), String> {
    if let Some(name) = chosen_model::word_choice(word) {
        model_tools::pick(pill_config, name);
        model_list::refresh(pill_config);
        picked_model::sync(pill_config);
        Ok(())
    } else if let Some(id) = word.strip_prefix("model_") {
        picked_model::pick(pill_config, id)
    } else {
        Ok(())
    }
}

/// Carries out a mute word, a model word or `app_exit` (which ends the app). A model word that is
/// not one of the four is ignored.
pub fn apply(word: &str, conv: &mut Conversation, pill_config: &Path, speech_cancel: &AtomicBool, exit: (&mut TurnRunner, &BarSink, &mut Option<Child>)) {
    if word == "app_exit" {
        crate::settings_exit::app_exit::run(conv, exit.0, speech_cancel, exit.1, exit.2);
    } else if time_style::is_word(word) {
        time_style::apply(word, pill_config);
    } else if downloads::is_word(word) {
        downloads::apply(word, exit.1, pill_config);
    } else if word.starts_with("remove_model_") {
        removal::apply(word, exit.1, pill_config);
    } else if model_actions::is_action(word) {
        model_actions::apply(word, pill_config);
    } else if word.starts_with("model_") {
        let _ = pick_word(word, pill_config);
    } else if matches!(word, "mute_on" | "mute_off") {
        conv.set_muted(word == "mute_on", pill_config);
        if conv.muted() {
            speech_cancel.store(true, Ordering::SeqCst);
            crate::bluetooth_output::live().settle();
        }
    }
}
