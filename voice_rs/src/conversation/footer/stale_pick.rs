//! A footer answer for a question that is not open any more. A node marked `replay` in the
//! dialogue file is reopened and the pick gets the reply an in-time pick gets; any other node gets
//! the timed out reply and the empty footer. Either way one decision row is written.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use leko_glide::scoring::Scorer;
use leko_glide::DecisionError;

use super::line::{spoken_words, FooterLine};
use crate::conversation::footer_of;
use crate::dialog::spec::{self, dialogue_flow::text_turn};
use crate::playbook::turn_log::TurnLog;
use crate::replies::VoiceTurnResult;
use crate::turn_context::TurnContext;
use crate::workers::TtsBackend;

/// True when `line` is a pick for a question that is not the open one.
pub fn is_stale(ctx: &TurnContext, line: &FooterLine) -> bool {
    let card = matches!(line, FooterLine::Pick { node, .. } if crate::conversation::rule_footer::rule_action::is_card_node(node));
    !card && matches!(line, FooterLine::Pick { node, .. } if ctx.dialog.frame.open.as_deref() != Some(node.as_str()))
}

/// The words of a late pick on a replay node, with that node opened again; None when the node
/// is not a replay node or does not offer the option.
fn reopen(ctx: &mut TurnContext, node: &str, id: &str) -> Option<String> {
    if !spec::current().nodes.get(node).is_some_and(|n| n.replay) {
        return None;
    }
    let before = ctx.dialog.frame.open.replace(node.to_string());
    let words = spoken_words(&footer_of(ctx), node, id);
    if words.is_none() {
        ctx.dialog.frame.open = before;
    }
    words
}

/// Runs a late footer pick. Always gives a result, never None.
#[allow(clippy::too_many_arguments)]
pub fn run(
    scorer: &dyn Scorer,
    tts: &dyn TtsBackend,
    ctx: &mut TurnContext,
    line: &FooterLine,
    rules_path: &Path,
    pill_config_path: &Path,
    decision_log_path: &Path,
    cancel: Option<&AtomicBool>,
) -> Result<VoiceTurnResult, DecisionError> {
    let now = ctx.clock.instant();
    ctx.expire_if_needed(now);
    let FooterLine::Pick { node, id } = line else { return Ok(timed_out(ctx, line.node(), decision_log_path)) };
    if let Some(words) = reopen(ctx, node, id) {
        if let Some(res) = text_turn::run(scorer, tts, ctx, Some(node), &words, rules_path, pill_config_path, decision_log_path, cancel)? {
            return Ok(res);
        }
    }
    Ok(timed_out(ctx, node, decision_log_path))
}

/// The timed out reply: the empty footer goes out and one row is logged.
fn timed_out(ctx: &mut TurnContext, node: &str, decision_log_path: &Path) -> VoiceTurnResult {
    let speech = spec::say("general.timed_out", &[]);
    let res = VoiceTurnResult { predicted: "timed_out".to_string(), speech: Some(speech.clone()), draft_preserved: false };
    let mut log = TurnLog::start(ctx, decision_log_path);
    log.extra.push(("late_pick".to_string(), serde_json::Value::from(node)));
    let ts_ms = ctx.clock.proof_now().moment.utc.timestamp_millis();
    log.finish(decision_log_path, ts_ms, &format!("late pick for {node}"), Some(&res));
    ctx.dialog.frame.open = None;
    let now = ctx.clock.instant();
    ctx.note_reply(&speech, now);
    res
}
