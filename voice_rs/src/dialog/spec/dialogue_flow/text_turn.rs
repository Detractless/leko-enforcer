//! One entry for a picked option or typed text. It runs the same turn as speech after speech to
//! text, so the reply, the history and the open question come out the same. A pick for a
//! question that is no longer open changes nothing.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use leko_glide::scoring::Scorer;
use leko_glide::DecisionError;

use crate::replies::{handle_text_turn, VoiceTurnResult};
use crate::turn_context::TurnContext;
use crate::workers::TtsBackend;

/// Runs `text` as a turn. `node` is the open question a pick answers; when it is not the open
/// one any more (the user spoke first, 50 seconds passed, the thread closed) nothing happens and
/// None comes back. Typed text passes no node.
#[allow(clippy::too_many_arguments)]
pub fn run(
    scorer: &dyn Scorer,
    tts: &dyn TtsBackend,
    ctx: &mut TurnContext,
    node: Option<&str>,
    text: &str,
    rules_path: &Path,
    pill_config_path: &Path,
    decision_log_path: &Path,
    cancel: Option<&AtomicBool>,
) -> Result<Option<VoiceTurnResult>, DecisionError> {
    let now = ctx.clock.instant();
    ctx.expire_if_needed(now);
    if node.is_some() && ctx.dialog.frame.open.as_deref() != node {
        return Ok(None);
    }
    // A tap or a typed card field is the user's own pick: the app reads it, no model is asked.
    ctx.dialog.frame.from_footer = node.is_some();
    let done = handle_text_turn(scorer, tts, ctx, text, rules_path, pill_config_path, decision_log_path, cancel);
    ctx.dialog.frame.from_footer = false;
    done.map(Some)
}
