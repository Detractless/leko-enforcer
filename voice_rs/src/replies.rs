use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use leko_glide::scoring::Scorer;
use leko_glide::DecisionError;
use serde_json::json;

use crate::audio::normalize_quiet_speech;
use crate::dialog::term_help::{self, label_reply};
use crate::dialog::actions::turn_steps::{self, TurnIn};
use crate::spoken_to_written::normalize_written_text;
use crate::turn_context::{append_decision_log, execute_core_command, TurnContext};
use crate::isolation::isolate_turn;
use crate::ui_bridge::TurnRequest;
use crate::workers::{SttBackend, TtsBackend};

pub const REPLY_GREETING: &str = "I'm here. What do you need?";
pub const REPLY_ACK: &str = "Anytime. Let me know if you need anything else.";
pub const REPLY_UNSUPPORTED: &str =
    "I can't do that yet. I can help with blocking rules, schedules, timers, and passes.";
pub const REPLY_GIBBERISH: &str = "I didn't quite catch that. Try again whenever you're ready.";
pub const REPLY_CANCEL: &str = "Got it. No changes made.";
/// The real actions Maeve can take, named in every capability reply.
pub const CAPABILITY_ACTIONS: &str =
    "I can block a site, an app or a policy pack for a set time, seal a block, and check or list your rules.";
pub const REPLY_CAPABILITY: &str = "I can block a site, an app or a policy pack for a set time, seal a block, and check or list your rules. Try saying block YouTube for an hour.";
pub const REPLY_COACHING: &str =
    "Take a breath. Your current rules are still holding, and we can adjust them when you're ready.";
pub const REPLY_TERM: &str =
    "I can explain target, schedule, seal, pass, policy pack, custom rule and Pomodoro. Which one?";
pub const REPLY_FOCUS_HELP: &str = "Want me to block YouTube and Reddit for an hour so you can focus?";
const UI_WORDS: [&str; 7] = ["light mode", "light theme", "light pill", "dark mode", "dark theme", "dark pill", "quiet timer"];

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
    if let Some(speech) = res.speech.as_deref() {
        let now = ctx.clock.instant();
        ctx.note_reply(speech, now);
    }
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
    let started = ctx.clock.instant();
    ctx.expire_if_needed(started);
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
        return Ok(VoiceTurnResult { predicted: predicted.to_string(), speech: Some(reply.to_string()), draft_preserved: ctx.dialog.frame.is_open() });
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
                draft_preserved: ctx.dialog.frame.is_open(),
            });
        }
    }

    if let Some(reply) = crate::browser_guard_voice::answer(&normalized, rules_path) {
        let _ = tts.speak(&reply);
        return Ok(VoiceTurnResult { predicted: "inspect_state".to_string(), speech: Some(reply), draft_preserved: ctx.dialog.frame.is_open() });
    }

    let apps = ctx.apps.clone();
    let input = TurnIn { text: &normalized, rules_path, apps: &apps, now: ctx.clock.proof_now() };
    if let Some(reply) = turn_steps::before_route(&mut ctx.dialog.frame, &input) {
        let _ = tts.speak(&reply);
        return Ok(VoiceTurnResult { predicted: "change_state".to_string(), speech: Some(reply), draft_preserved: ctx.dialog.frame.is_open() });
    }

    let active_text = normalized.clone();
    let mut out = ctx.dialog.route_in(scorer, &active_text, None)?;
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
        drop_waiting(ctx);
        return Ok(VoiceTurnResult { predicted: out.predicted, speech: None, draft_preserved: ctx.dialog.frame.is_open() });
    }

    // Help about Leko itself is answered from the setup; the router still saw the same prompts.
    let help = (out.predicted != "follow_up").then(|| term_help::answer(&mut ctx.dialog.frame, &input)).flatten();
    // Stage 0 follow ups edit the open block; a new topic runs against an empty one instead.
    if out.predicted == "follow_up" {
        out.predicted = "change_state".to_string();
    }
    let speech = if help.is_some() { help } else { match out.predicted.as_str() {
        "change_state" => turn_steps::after_route(&mut ctx.dialog.frame, &out.stage0, &input)
            .or_else(|| execute_core_command(&out.predicted, &active_text, rules_path, pill_config_path))
            .or_else(|| Some("Done.".to_string())),
        "inspect_state" => turn_steps::inspect(&mut ctx.dialog.frame, &input)
            .or_else(|| execute_core_command(&out.predicted, &active_text, rules_path, pill_config_path))
            .or_else(|| Some("Everything looks clear right now.".to_string())),
        "unsupported_feature_request" => Some(REPLY_UNSUPPORTED.to_string()),
        "gibberish_or_aborted" => {
            if out.path == "standalone_cancel_immediate_exit" {
                drop_waiting(ctx);
                Some(REPLY_CANCEL.to_string())
            } else {
                Some(REPLY_GIBBERISH.to_string())
            }
        }
        "ask_capability" | "explain_term" | "coaching_or_venting" => Some(label_reply(&out.predicted, &mut ctx.dialog.frame, &input)),
        "conversation_or_help" => Some(label_reply(&out.sub_label, &mut ctx.dialog.frame, &input)),
        _ => None,
    } };

    if is_cancelled(cancel) {
        return Err(DecisionError::Runtime("turn cancelled".to_string()));
    }
    if let Some(ref s) = speech {
        let _ = tts.speak(s);
    }

    Ok(VoiceTurnResult { predicted: out.predicted, speech, draft_preserved: ctx.dialog.frame.is_open() })
}

/// A cancel drops the waiting question and the draft still being built.
fn drop_waiting(ctx: &mut TurnContext) {
    ctx.dialog.frame.pending_question = None;
    if ctx.dialog.frame.draft.as_ref().is_some_and(|d| !d.is_applied()) {
        ctx.dialog.frame.draft = None;
    }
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
