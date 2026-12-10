//! What the pill actions that end or silence a turn do, and what a muted reply sends back.

use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;

use super::Conversation;
use crate::bluetooth_output::Warmer;
use crate::ui_bridge::{event_reply_card, event_state, TurnRunner};

/// The three ways a turn is silenced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Silence {
    /// `hush`: the context stays.
    Hush,
    /// `stop` and `ptt_cancel`: the context is emptied.
    Stop,
    /// `thread_end`: the context is emptied.
    ThreadEnd,
}

/// Cancels the running turn and the speech, lets the wake tone go after the short time, then
/// keeps or empties the context. It emits nothing and never waits.
pub fn silence(kind: Silence, conv: &mut Conversation, runner: &mut TurnRunner, speech_cancel: &AtomicBool, warmer: &Warmer) {
    runner.cancel();
    speech_cancel.store(true, Ordering::SeqCst);
    warmer.settle();
    match kind {
        Silence::Hush => conv.hush(),
        Silence::Stop | Silence::ThreadEnd => conv.reset(),
    }
}

/// A reply while the voice is muted: the card text, then idle. No speaking message, no speech,
/// no audio process; the wake tone is let go in the usual short time.
pub fn show_muted_reply(text: &str, emit: &mut dyn FnMut(Value), warmer: &Warmer) {
    if !text.trim().is_empty() {
        emit(event_reply_card(text));
    }
    emit(event_state("idle", None));
    warmer.settle();
}
