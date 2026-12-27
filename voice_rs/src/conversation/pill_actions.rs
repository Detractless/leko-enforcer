//! What the pill actions that end or silence a turn do, and what a muted reply sends back.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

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

/// A press: the mic opens and `listening` goes out before any worker warms, so a cold prespawn
/// never delays the capture or the cue and the first words are not clipped into a short tap.
/// `warm` runs last and gets the open mic. Returns the mic, or none when it failed to open.
pub fn open_hold<M>(open_mic: impl FnOnce() -> Result<M, String>, emit: &mut dyn FnMut(Value), warm: impl FnOnce(Option<&M>)) -> Option<M> {
    let (start, at) = (Instant::now(), crate::dictation::log_clock());
    let mic = match open_mic() {
        Ok(m) => {
            emit(event_state("listening", None));
            Some(m)
        }
        Err(e) => {
            eprintln!("[leko-voice] mic error: {e}");
            emit(event_state("error", Some(&e)));
            std::thread::sleep(Duration::from_millis(600));
            emit(event_state("idle", None));
            None
        }
    };
    let mic_ms = start.elapsed().as_millis();
    warm(mic.as_ref());
    eprintln!("[leko-voice] ptt_start at={at} mic_ms={mic_ms} warm_ms={}", start.elapsed().as_millis() - mic_ms);
    mic
}

/// A turn that ended with no reply: one log line with why and how long it ran. The pill goes
/// back to idle unless a new hold has begun since, so it never stays on "Thinking".
pub fn end_without_reply(reason: &str, turn_ms: u128, busy: bool, emit: &mut dyn FnMut(Value)) {
    eprintln!("[leko-voice] turn ended without a reply reason={reason} turn_ms={turn_ms} hold_open={busy}");
    if !busy {
        emit(event_state("idle", None));
    }
}

/// The least time "Thinking" stays up before a reply with the voice off.
pub const THINK_MIN_MS: u64 = 700;

/// How long the words of an unspoken reply take to appear: about four words a second, six
/// seconds at most.
pub fn reading_ms(text: &str) -> u64 {
    (text.split_whitespace().count() as u64 * 250).min(6000)
}

/// A reply while the voice is off, shown the way a spoken one is: "Thinking" stays up for its
/// least time (`turn_ms` is how long the turn has run), then the card comes. The wait runs on its
/// own thread and a stop or a new turn drops it. A turn with nothing to say is answered at once.
pub fn show_muted_reply(turn_ms: u128, text: String, speech_cancel: &mut Arc<AtomicBool>, mut emit: impl FnMut(Value) + Send + 'static) {
    let live = crate::bluetooth_output::live();
    if text.trim().is_empty() {
        return muted_reply_now(&text, &mut emit, live);
    }
    speech_cancel.store(true, Ordering::SeqCst);
    let cancel = Arc::new(AtomicBool::new(false));
    *speech_cancel = Arc::clone(&cancel);
    let wait = THINK_MIN_MS.saturating_sub(u64::try_from(turn_ms).unwrap_or(u64::MAX));
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(wait));
        if !cancel.load(Ordering::SeqCst) {
            muted_reply_now(&text, &mut emit, live);
        }
    });
}

/// The card of a reply while the voice is off, then idle. The card carries its reading time, so
/// the words still come one at a time. No speaking message, no speech, no audio process; the wake
/// tone is let go in the usual short time.
pub fn muted_reply_now(text: &str, emit: &mut dyn FnMut(Value), warmer: &Warmer) {
    if text.trim().is_empty() {
        silent_reply(emit);
    } else {
        let mut card = event_reply_card(text);
        card["duration_ms"] = Value::from(reading_ms(text));
        emit(card);
        emit(event_state("idle", None));
    }
    warmer.settle();
}

/// A turn with nothing to say. A card that changed in place (a toggle, a staged edit, a usage
/// flip) goes back with no text and nothing else: its click sent no thinking state, so any speech
/// still playing keeps going and ends with its own idle. Any other silent turn ends with idle.
pub fn silent_reply(emit: &mut dyn FnMut(Value)) {
    silent_reply_for(crate::dialog::rule_form::payload::current().as_ref(), emit);
}

/// `silent_reply` for the held payload `held`.
pub fn silent_reply_for(held: Option<&Value>, emit: &mut dyn FnMut(Value)) {
    if held.is_some_and(|held| held["in_place"] == true) {
        emit(event_reply_card(""));
    } else {
        emit(event_state("idle", None));
    }
}
