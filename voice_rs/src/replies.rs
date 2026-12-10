use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use leko_glide::scoring::Scorer;
use leko_glide::DecisionError;
use serde_json::json;

use crate::audio::normalize_quiet_speech;
use crate::dialog::block_step;
use crate::spoken_to_written::normalize_written_text;
use crate::turn_context::{
    append_decision_log, build_draft, execute_core_command, next_verification_style,
    should_verify, TurnContext,
};
use crate::isolation::isolate_turn;
use crate::ui_bridge::TurnRequest;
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
pub const REPLY_TERM: &str = "A sealed rule prevents early bypass until its timer or schedule ends.";
pub const REPLY_FOCUS_HELP: &str =
    "Pick one small task and give it 25 minutes. I can block your distracting sites while you work.";
const UI_WORDS: [&str; 7] = ["light mode", "light theme", "light pill", "dark mode", "dark theme", "dark pill", "quiet timer"];

/// The reply for one kind of help: each Tier 2 help label has its own branch.
pub fn help_reply(sub_label: &str) -> String {
    match sub_label {
        "ask_capability" => REPLY_CAPABILITY,
        "explain_term" => REPLY_TERM,
        "practical_focus_help" => REPLY_FOCUS_HELP,
        _ => REPLY_COACHING,
    }
    .to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceTurnResult {
    pub predicted: String,
    pub speech: Option<String>,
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

/// Route a voice turn through Pass K, and calm Maeve replies.
pub fn handle_voice_turn(
    scorer: &dyn Scorer,
    stt: &dyn SttBackend,
    tts: &dyn TtsBackend,
    ctx: &mut TurnContext,
    audio_16k: &[f32],
    initial_transcript: &str,
) -> Result<VoiceTurnResult, DecisionError> {
    let empty = Path::new("");
    handle_voice_turn_with_paths(scorer, stt, tts, ctx, audio_16k, initial_transcript, empty, empty, empty)
}

fn is_cancelled(cancel: Option<&AtomicBool>) -> bool {
    cancel.is_some_and(|c| c.load(Ordering::Relaxed))
}

/// Live-wired voice turn: ITN -> Pass K -> TurnContext/Draft/Verification -> leko-core -> decision_log.
#[allow(clippy::too_many_arguments)]
pub fn handle_voice_turn_with_paths(
    scorer: &dyn Scorer,
    stt: &dyn SttBackend,
    tts: &dyn TtsBackend,
    ctx: &mut TurnContext,
    audio_16k: &[f32],
    initial_transcript: &str,
    rules_path: &Path,
    pill_config_path: &Path,
    decision_log_path: &Path,
) -> Result<VoiceTurnResult, DecisionError> {
    handle_voice_turn_cancellable(
        scorer,
        stt,
        tts,
        ctx,
        audio_16k,
        initial_transcript,
        rules_path,
        pill_config_path,
        decision_log_path,
        None,
    )
}

/// Cancellable voice turn handler; aborts cleanly before side effects when `cancel` is set.
/// A finished turn joins the thread's history; a cancelled one leaves no trace.
#[allow(clippy::too_many_arguments)]
pub fn handle_voice_turn_cancellable(
    scorer: &dyn Scorer,
    stt: &dyn SttBackend,
    tts: &dyn TtsBackend,
    ctx: &mut TurnContext,
    audio_16k: &[f32],
    initial_transcript: &str,
    rules_path: &Path,
    pill_config_path: &Path,
    decision_log_path: &Path,
    cancel: Option<&AtomicBool>,
) -> Result<VoiceTurnResult, DecisionError> {
    let res = turn_body(scorer, stt, tts, ctx, audio_16k, initial_transcript, rules_path, pill_config_path, decision_log_path, cancel)?;
    ctx.dialog.note_turn(&normalize_written_text(initial_transcript), res.speech.as_deref());
    Ok(res)
}

/// `_stt` and `_audio_16k` are kept so callers do not change; no second STT pass runs any more.
#[allow(clippy::too_many_arguments)]
fn turn_body(
    scorer: &dyn Scorer,
    _stt: &dyn SttBackend,
    tts: &dyn TtsBackend,
    ctx: &mut TurnContext,
    _audio_16k: &[f32],
    initial_transcript: &str,
    rules_path: &Path,
    pill_config_path: &Path,
    decision_log_path: &Path,
    cancel: Option<&AtomicBool>,
) -> Result<VoiceTurnResult, DecisionError> {
    if is_cancelled(cancel) {
        return Err(DecisionError::Runtime("turn cancelled".to_string()));
    }
    if ctx.is_expired(std::time::Instant::now()) {
        let thread = std::mem::take(&mut ctx.dialog);
        *ctx = TurnContext::default();
        ctx.dialog = thread;
    }
    let normalized = normalize_written_text(initial_transcript);
    let canned = if is_greeting(&normalized) {
        Some(("greeting", REPLY_GREETING))
    } else if is_ack(&normalized) {
        Some(("acknowledgment", REPLY_ACK))
    } else {
        None
    };
    if let Some((predicted, reply)) = canned {
        if is_cancelled(cancel) {
            return Err(DecisionError::Runtime("turn cancelled".to_string()));
        }
        let _ = tts.speak(reply);
        return Ok(VoiceTurnResult { predicted: predicted.to_string(), speech: Some(reply.to_string()), draft_preserved: ctx.active_draft.is_some() });
    }
    let lower_norm = normalized.to_lowercase();
    if UI_WORDS.iter().any(|w| lower_norm.contains(w)) {
        if is_cancelled(cancel) {
            return Err(DecisionError::Runtime("turn cancelled".to_string()));
        }
        if let Some(reply) = execute_core_command("change_state", &normalized, rules_path, pill_config_path) {
            let _ = tts.speak(&reply);
            return Ok(VoiceTurnResult {
                predicted: "change_state".to_string(),
                speech: Some(reply),
                draft_preserved: ctx.active_draft.is_some(),
            });
        }
    }

    if let Some(reply) = crate::browser_guard_voice::answer(&normalized) {
        let _ = tts.speak(&reply);
        return Ok(VoiceTurnResult { predicted: "inspect_state".to_string(), speech: Some(reply), draft_preserved: ctx.active_draft.is_some() });
    }

    if let Some(reply) = block_step::answer_pending(&mut ctx.dialog.block, &normalized, rules_path) {
        let _ = tts.speak(&reply);
        return Ok(VoiceTurnResult { predicted: "change_state".to_string(), speech: Some(reply), draft_preserved: ctx.dialog.block.is_some() });
    }

    let active_text = normalized;
    let pending = ctx.pending_action.as_ref().and_then(|p| p.as_str()).map(str::to_string);
    let mut out = ctx.dialog.route_in(scorer, &active_text, pending.as_deref())?;
    if is_cancelled(cancel) {
        return Err(DecisionError::Runtime("turn cancelled".to_string()));
    }

    if !decision_log_path.as_os_str().is_empty() {
        let _ = append_decision_log(
            decision_log_path,
            &json!({
                "engine": "glide",
                "utterance": active_text,
                "outcome": out.predicted,
                "path": out.path,
                "sub_label": out.sub_label,
                "stage0": out.stage0,
                "weak_moment_abort": out.weak_moment_abort,
            }),
        );
    }

    if out.weak_moment_abort {
        ctx.pending_action = None;
        return Ok(VoiceTurnResult { predicted: out.predicted, speech: None, draft_preserved: ctx.active_draft.is_some() });
    }

    // Stage 0 follow ups edit the open block; a new topic runs against an empty one instead.
    if out.predicted == "follow_up" {
        out.predicted = "change_state".to_string();
    }
    let block_reply = match out.predicted.as_str() {
        "change_state" if out.stage0 == "new_topic" => {
            let mut scratch = None;
            let reply = block_step::follow_up(&mut scratch, &active_text, rules_path);
            if scratch.is_some() && ctx.dialog.block.as_ref().is_none_or(|b| b.is_applied()) {
                ctx.dialog.block = scratch;
            }
            reply
        }
        "change_state" => block_step::follow_up(&mut ctx.dialog.block, &active_text, rules_path),
        _ => None,
    };
    let speech = match out.predicted.as_str() {
        "change_state" if block_reply.is_some() => block_reply,
        "change_state" => {
            let extracted = ctx.active_draft.clone().unwrap_or_default();
            let step = build_draft(&active_text, &extracted, false);
            let lower = active_text.to_lowercase();
            let high_impact = lower.contains("seal") || lower.contains("delete") || lower.contains("remove");
            let question_phrased = active_text.trim_end().ends_with('?');
            if should_verify(out.weak_moment_abort, false, high_impact, question_phrased, !step.missing.is_empty(), 0.25)
                && ctx.pending_action.is_none()
            {
                ctx.pending_action = Some(json!(active_text.clone()));
                ctx.active_draft = Some(step.prefilled.clone());
                let (_style, prompt) = next_verification_style(ctx);
                let q = step.question.unwrap_or_default();
                Some(format!("{prompt} {q}").trim().to_string())
            } else {
                ctx.pending_action = None;
                ctx.active_draft = None;
                execute_core_command(&out.predicted, &active_text, rules_path, pill_config_path)
                    .or(step.question)
                    .or_else(|| Some("Done.".to_string()))
            }
        }
        "inspect_state" => {
            execute_core_command(&out.predicted, &active_text, rules_path, pill_config_path)
                .or_else(|| Some("Everything looks clear right now.".to_string()))
        }
        "unsupported_feature_request" => Some(REPLY_UNSUPPORTED.to_string()),
        "gibberish_or_aborted" => {
            if out.path == "standalone_cancel_immediate_exit" {
                ctx.active_draft = None;
                ctx.pending_action = None;
                Some(REPLY_CANCEL.to_string())
            } else {
                Some(REPLY_GIBBERISH.to_string())
            }
        }
        "ask_capability" | "explain_term" | "coaching_or_venting" => Some(help_reply(&out.predicted)),
        "conversation_or_help" => Some(help_reply(&out.sub_label)),
        _ => None,
    };

    if is_cancelled(cancel) {
        return Err(DecisionError::Runtime("turn cancelled".to_string()));
    }
    if let Some(ref s) = speech {
        let _ = tts.speak(s);
    }

    Ok(VoiceTurnResult { predicted: out.predicted, speech, draft_preserved: ctx.active_draft.is_some() })
}

#[derive(Debug)]
pub enum TurnResult {
    Cancelled,
    Ignored,
    Completed { speech: Option<String>, ctx: TurnContext },
    Error(String),
}

#[derive(Debug)]
pub enum TurnSignal {
    Thinking { turn_id: u64, query: String },
    Done { turn_id: u64, result: TurnResult },
}

impl TurnSignal {
    pub fn turn_id(&self) -> u64 {
        match self { TurnSignal::Thinking { turn_id, .. } | TurnSignal::Done { turn_id, .. } => *turn_id }
    }
}

struct SilentTts;
impl TtsBackend for SilentTts {
    fn speak(&self, _text: &str) -> Result<(), String> { Ok(()) }
    fn is_loaded(&self) -> bool { false }
    fn unload(&self) {}
}

pub fn run_turn(req: &TurnRequest, cancel: &AtomicBool, tx: &mpsc::Sender<TurnSignal>, turn_id: u64) -> TurnResult {
    let mut pcm = req.pcm.clone();
    let gain = normalize_quiet_speech(&mut pcm);
    eprintln!("[leko-voice] turn gain {gain:.4}");
    if cancel.load(Ordering::Relaxed) { return TurnResult::Cancelled; }
    let feed = req.isolation_feed.lock().ok().and_then(|mut f| f.take());
    if !isolate_turn(&mut pcm, &req.pcm, gain, feed, &req.support_dir, Some(cancel)) {
        return if cancel.load(Ordering::Relaxed) { TurnResult::Cancelled } else { TurnResult::Ignored };
    }
    let initial = match req.stt.transcribe_primary_cancellable(&pcm, cancel) {
        Ok(text) => text,
        Err(e) => { req.stt.finish_turn(); return if cancel.load(Ordering::Relaxed) { TurnResult::Cancelled } else { TurnResult::Error(e) }; }
    };
    req.stt.finish_turn();
    let query = normalize_written_text(&initial);
    if cancel.load(Ordering::Relaxed) { return TurnResult::Cancelled; }
    if query.trim().is_empty() { return TurnResult::Ignored; }
    let _ = tx.send(TurnSignal::Thinking { turn_id, query: query.clone() });
    if cancel.load(Ordering::Relaxed) { return TurnResult::Cancelled; }
    let mut ctx = req.ctx.clone();
    match handle_voice_turn_cancellable(req.glide.as_ref(), req.stt.as_ref(), &SilentTts, &mut ctx, &pcm, &query, &req.rules_path, &req.pill_config_path, &req.decision_log_path, Some(cancel)) {
        Ok(res) if !cancel.load(Ordering::Relaxed) => TurnResult::Completed { speech: res.speech, ctx },
        Err(e) if !cancel.load(Ordering::Relaxed) => TurnResult::Error(format!("{e:?}")),
        _ => TurnResult::Cancelled,
    }
}
