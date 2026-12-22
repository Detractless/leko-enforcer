//! The model picked in the chat bar: which tool decides each message, the saved choice and the
//! tools that are set up. The main loop makes one call for every word the bar sends that is about
//! the mute choice or the model.

pub mod chosen_model;
pub mod model_tools;
pub mod model_turn;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::conversation::Conversation;

/// True for the words `apply` handles.
pub fn is_word(word: &str) -> bool {
    matches!(word, "mute_on" | "mute_off") || word.starts_with("model_")
}

/// Carries out a mute word or a model word. A model word that is not one of the four is ignored.
pub fn apply(word: &str, conv: &mut Conversation, pill_config: &Path, speech_cancel: &AtomicBool) {
    if let Some(name) = chosen_model::word_choice(word) {
        model_tools::pick(pill_config, name);
    } else if matches!(word, "mute_on" | "mute_off") {
        conv.set_muted(word == "mute_on", pill_config);
        if conv.muted() {
            speech_cancel.store(true, Ordering::SeqCst);
            crate::bluetooth_output::live().settle();
        }
    }
}
