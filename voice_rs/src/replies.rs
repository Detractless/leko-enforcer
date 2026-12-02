use leko_glide::pass_k::route_turn;
use leko_glide::scoring::Scorer;
use leko_glide::DecisionError;

use crate::turn_context::TurnContext;
use crate::workers::{SttBackend, TtsBackend};

pub const REPLY_GREETING: &str = "I'm here. What do you need?";
pub const REPLY_ACK: &str = "Anytime. Let me know if you need anything else.";
pub const REPLY_UNSUPPORTED: &str =
    "I can't do that yet. I can help with blocking rules, schedules, timers, and passes.";
pub const REPLY_GIBBERISH: &str = "I didn't quite catch that. Try again whenever you're ready.";
pub const REPLY_CANCEL: &str = "Got it. No changes made.";
pub const REPLY_CAPABILITY: &str =
    "I can help you create, edit, or check blocking rules, schedules, timers, and passes.";
pub const REPLY_COACHING: &str =
    "Take a breath. Your current rules are still holding, and we can adjust them when you're ready.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceTurnResult {
    pub predicted: String,
    pub speech: Option<String>,
    pub parakeet_retried: bool,
    pub draft_preserved: bool,
}

fn is_greeting(text: &str) -> bool {
    matches!(
        text.trim().to_ascii_lowercase().trim_end_matches(&['.', '!', '?'][..]),
        "hi" | "hello" | "hey" | "hey maeve" | "hi maeve"
    )
}

fn is_ack(text: &str) -> bool {
    matches!(
        text.trim().to_ascii_lowercase().trim_end_matches(&['.', '!', '?'][..]),
        "thanks" | "thank you" | "got it" | "okay" | "ok" | "cool"
    )
}

/// Route a voice turn through Pass K, single Parakeet retry, and calm Maeve replies.
pub fn handle_voice_turn(
    scorer: &dyn Scorer,
    stt: &dyn SttBackend,
    tts: &dyn TtsBackend,
    ctx: &mut TurnContext,
    audio_16k: &[f32],
    initial_transcript: &str,
) -> Result<VoiceTurnResult, DecisionError> {
    if is_greeting(initial_transcript) {
        let _ = tts.speak(REPLY_GREETING);
        return Ok(VoiceTurnResult {
            predicted: "greeting".to_string(),
            speech: Some(REPLY_GREETING.to_string()),
            parakeet_retried: false,
            draft_preserved: ctx.active_draft.is_some(),
        });
    }
    if is_ack(initial_transcript) {
        let _ = tts.speak(REPLY_ACK);
        return Ok(VoiceTurnResult {
            predicted: "acknowledgment".to_string(),
            speech: Some(REPLY_ACK.to_string()),
            parakeet_retried: false,
            draft_preserved: ctx.active_draft.is_some(),
        });
    }

    let mut out = route_turn(scorer, initial_transcript, "tier1_outcome", "")?;
    let mut retried = false;
    if out.needs_stt_retry {
        retried = true;
        if let Ok(retry_text) = stt.transcribe_parakeet_retry(audio_16k) {
            if !retry_text.trim().is_empty() && retry_text.trim() != initial_transcript.trim() {
                out = route_turn(scorer, &retry_text, "tier1_outcome", "")?;
            }
        }
    }

    if out.weak_moment_abort {
        ctx.pending_action = None;
        return Ok(VoiceTurnResult {
            predicted: out.predicted,
            speech: None,
            parakeet_retried: retried,
            draft_preserved: ctx.active_draft.is_some(),
        });
    }

    let speech = match out.predicted.as_str() {
        "unsupported_feature_request" => Some(REPLY_UNSUPPORTED.to_string()),
        "gibberish_or_aborted" => {
            if out.path == "standalone_cancel_immediate_exit" {
                Some(REPLY_CANCEL.to_string())
            } else {
                Some(REPLY_GIBBERISH.to_string())
            }
        }
        "ask_capability" => Some(REPLY_CAPABILITY.to_string()),
        "explain_term" => Some("A sealed rule prevents early bypass until its timer or schedule ends.".to_string()),
        "coaching_or_venting" | "conversation_or_help" => Some(REPLY_COACHING.to_string()),
        _ => None,
    };

    if let Some(ref s) = speech {
        let _ = tts.speak(s);
    }

    Ok(VoiceTurnResult {
        predicted: out.predicted,
        speech,
        parakeet_retried: retried,
        draft_preserved: ctx.active_draft.is_some(),
    })
}
