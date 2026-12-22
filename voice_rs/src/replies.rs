use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use leko_glide::scoring::Scorer;
use leko_glide::DecisionError;
use serde_json::json;

use crate::audio::normalize_quiet_speech;
use crate::dialog::spec::{self, spec_wording};
use crate::dialog::term_help::{self, label_reply};
use crate::dialog::actions::{setup_answers::pick_answer, turn_steps::{self, TurnIn}};
use crate::spoken_to_written::normalize_written_text;
use crate::playbook::{self, turn_log::TurnLog, Hit};
use crate::turn_context::{execute_core_command, TurnContext};
use crate::isolation::isolate_turn;
use crate::ui_bridge::TurnRequest;
use crate::workers::{SttBackend, TtsBackend};

const UI_WORDS: [&str; 7] = ["light mode", "light theme", "light pill", "dark mode", "dark theme", "dark pill", "quiet timer"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceTurnResult {
    pub predicted: String,
    pub speech: Option<String>,
    pub draft_preserved: bool,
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
    let _ = (stt, audio_16k);
    handle_text_turn(scorer, tts, ctx, initial_transcript, rules_path, pill_config_path, decision_log_path, cancel)
}

/// Every step after speech to text: the one turn a spoken sentence, a typed one and a picked
/// option all go through.
#[allow(clippy::too_many_arguments)]
pub fn handle_text_turn(
    scorer: &dyn Scorer,
    tts: &dyn TtsBackend,
    ctx: &mut TurnContext,
    initial_transcript: &str,
    rules_path: &Path,
    pill_config_path: &Path,
    decision_log_path: &Path,
    cancel: Option<&AtomicBool>,
) -> Result<VoiceTurnResult, DecisionError> {
    // One decision log row per turn, whichever step answered.
    let _teacher_turn = crate::teacher::turn_guard(decision_log_path);
    let mut log = TurnLog::start(ctx, decision_log_path);
    ctx.dialog.frame.start_turn();
    let res = turn_body(scorer, tts, ctx, initial_transcript, rules_path, pill_config_path, decision_log_path, cancel, &mut log);
    let ts_ms = ctx.clock.proof_now().moment.utc.timestamp_millis();
    log.picked(ctx.dialog.frame.pick_basis).finish(decision_log_path, ts_ms, &normalize_written_text(initial_transcript), res.as_ref().ok());
    let res = res?;
    ctx.dialog.note_turn(&normalize_written_text(initial_transcript), res.speech.as_deref());
    let asked = ctx.dialog.frame.next_open.take();
    if res.speech.is_some() {
        crate::dialog::candidates::settle(&mut ctx.dialog.frame, asked, rules_path, &ctx.apps);
    }
    if let Some(speech) = res.speech.as_deref() {
        let now = ctx.clock.instant();
        ctx.note_reply(speech, now);
    }
    Ok(res)
}

#[allow(clippy::too_many_arguments)]
fn turn_body(
    scorer: &dyn Scorer,
    tts: &dyn TtsBackend,
    ctx: &mut TurnContext,
    initial_transcript: &str,
    rules_path: &Path,
    pill_config_path: &Path,
    decision_log_path: &Path,
    cancel: Option<&AtomicBool>,
    log: &mut TurnLog,
) -> Result<VoiceTurnResult, DecisionError> {
    if is_cancelled(cancel) {
        return Err(DecisionError::Runtime("turn cancelled".to_string()));
    }
    spec::refresh_live();
    let started = ctx.clock.instant();
    ctx.expire_if_needed(started);
    let normalized = normalize_written_text(initial_transcript);
    if let Some((predicted, reply)) = spec_wording::phrases::canned(&normalized) {
        if is_cancelled(cancel) {
            return Err(DecisionError::Runtime("turn cancelled".to_string()));
        }
        let _ = tts.speak(&reply);
        return Ok(VoiceTurnResult { predicted: predicted.to_string(), speech: Some(reply), draft_preserved: ctx.dialog.frame.is_open() });
    }
    if term_help::catalog_question(&normalized) {
        let reply = crate::dialog::spec::dialogue_flow::ask(&mut ctx.dialog.frame, "ask_term", &[]);
        let _ = tts.speak(&reply);
        return Ok(VoiceTurnResult { predicted: "explain_term".into(), speech: Some(reply), draft_preserved: ctx.dialog.frame.is_open() });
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
    // Only stats the scanned folders; a change starts a background rescan, never a walk here.
    let _ = apps.rescan_if_changed();
    let before = TurnIn { text: &normalized, rules_path, apps: &apps, now: ctx.clock.proof_now() };
    if let Some(reply) = turn_steps::before_route(&mut ctx.dialog.frame, &before).or_else(|| pick_answer(&mut ctx.dialog.frame, &before)) {
        let _ = tts.speak(&reply);
        return Ok(VoiceTurnResult { predicted: "change_state".to_string(), speech: Some(reply), draft_preserved: ctx.dialog.frame.is_open() });
    }

    if let Some(reply) = crate::dialog::usage_answers::answer(&mut ctx.dialog.frame, &normalized, rules_path, &before.now) {
        let _ = tts.speak(&reply);
        return Ok(VoiceTurnResult { predicted: "inspect_state".to_string(), speech: Some(reply), draft_preserved: ctx.dialog.frame.is_open() });
    }
    // A learned sentence is answered here, or hands the router's own output to the dispatch below.
    let hit = playbook::answer(ctx, &normalized, rules_path, decision_log_path);
    if let Some(Hit::Reply { id, text }) = &hit {
        log.playbook_id = id.clone();
        let _ = tts.speak(text);
        return Ok(VoiceTurnResult { predicted: "inspect_state".to_string(), speech: Some(text.clone()), draft_preserved: ctx.dialog.frame.is_open() });
    }
    let (mut active_text, mut out) = match hit {
        Some(Hit::Route { id, route }) => {
            log.playbook_id = id;
            (route.sentence.clone(), playbook::route_outcome(&route))
        }
        _ => (normalized.clone(), ctx.dialog.route_in(scorer, &normalized, None)?),
    };
    if let Some(again) = ctx.dialog.route_again(scorer, &out, &active_text, &before)? { (active_text, out) = again; }
    if is_cancelled(cancel) {
        return Err(DecisionError::Runtime("turn cancelled".to_string()));
    }

    log.base = Some(json!({
        "engine": "glide",
        "utterance": active_text,
        "outcome": out.predicted,
        "path": out.path,
        "sub_label": out.sub_label,
        "stage0": out.stage0,
        "weak_moment_abort": out.weak_moment_abort,
    }));

    if out.weak_moment_abort {
        return Ok(VoiceTurnResult { predicted: out.predicted, speech: None, draft_preserved: ctx.dialog.frame.is_open() });
    }

    // Only when the local path gave up: the Teacher's answer, or a route for the dispatch below.
    let teach = crate::teacher::turn_step::ask(ctx, &normalized, &mut active_text, &mut out, log, rules_path, decision_log_path, cancel)?;
    if let Some(reply) = teach.spoken() {
        let _ = tts.speak(&reply);
        return Ok(VoiceTurnResult { predicted: out.predicted, speech: Some(reply), draft_preserved: ctx.dialog.frame.is_open() });
    }
    let input = TurnIn { text: &active_text, rules_path, apps: &apps, now: ctx.clock.proof_now() };
    // A rewording from the Teacher or a learned entry meets the front readers again, as if typed.
    let front = (active_text != normalized).then(|| turn_steps::before_route(&mut ctx.dialog.frame, &input)
        .or_else(|| pick_answer(&mut ctx.dialog.frame, &input)).or_else(|| crate::dialog::usage_answers::answer(&mut ctx.dialog.frame, &active_text, rules_path, &input.now))).flatten();
    // Help about Leko itself is answered from the setup; the router still saw the same prompts.
    let help = front.or_else(|| (out.predicted != "follow_up" || term_help::asks_term(&active_text)).then(|| term_help::answer(&mut ctx.dialog.frame, &input)).flatten());
    // Stage 0 follow ups edit the open block; a new topic runs against an empty one instead.
    if out.predicted == "follow_up" {
        out.predicted = "change_state".to_string();
    }
    let speech = if help.is_some() { help } else { match out.predicted.as_str() {
        "change_state" => turn_steps::after_route(&mut ctx.dialog.frame, &out.stage0, &input)
            .or_else(|| execute_core_command(&out.predicted, &active_text, rules_path, pill_config_path))
            .or_else(|| Some(turn_steps::unhandled_change(&mut ctx.dialog.frame, &out.sub_label, &active_text))),
        "inspect_state" => turn_steps::inspect(&mut ctx.dialog.frame, &input)
            .or_else(|| execute_core_command(&out.predicted, &active_text, rules_path, pill_config_path))
            .or_else(|| Some(spec::say("general.all_clear", &[]))),
        "unsupported_feature_request" => Some(spec_wording::boundary::unsupported_reply(&active_text)),
        "gibberish_or_aborted" => {
            if out.path == "standalone_cancel_immediate_exit" {
                ctx.dialog.frame.cancel_waiting();
                Some(spec::say("general.cancel", &[]))
            } else {
                ctx.dialog.frame.next_open = ctx.dialog.frame.open.clone();
                Some(spec::say("general.gibberish", &[]))
            }
        }
        "ask_capability" | "explain_term" | "coaching_or_venting" => Some(label_reply(&out.predicted, &mut ctx.dialog.frame, &input)),
        "conversation_or_help" => Some(label_reply(&out.sub_label, &mut ctx.dialog.frame, &input)),
        _ => None,
    } };

    if is_cancelled(cancel) {
        return Err(DecisionError::Runtime("turn cancelled".to_string()));
    }
    teach.finish(speech.as_deref(), rules_path, log);
    if let Some(ref s) = speech {
        let _ = tts.speak(s);
    }

    Ok(VoiceTurnResult { predicted: out.predicted, speech, draft_preserved: ctx.dialog.frame.is_open() })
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
    /// Words for the pill's text box (a fill turn).
    Transcript { turn_id: u64, text: String },
    Done { turn_id: u64, result: TurnResult },
}

impl TurnSignal {
    pub fn turn_id(&self) -> u64 {
        match self { TurnSignal::Thinking { turn_id, .. } | TurnSignal::Transcript { turn_id, .. } | TurnSignal::Done { turn_id, .. } => *turn_id }
    }
}

/// A speaker that says nothing: the reply is spoken later by the main loop.
pub struct SilentTts;
impl TtsBackend for SilentTts {
    fn speak(&self, _text: &str) -> Result<(), String> { Ok(()) }
    fn is_loaded(&self) -> bool { false }
    fn unload(&self) {}
}

/// A card mic turn with less speech than this does not type a lone filler word.
pub const FILL_FILLER_MS: u32 = 400;

pub fn run_turn(req: &TurnRequest, cancel: &AtomicBool, tx: &mpsc::Sender<TurnSignal>, turn_id: u64) -> TurnResult {
    let speech_ms = crate::isolation::verdict::speech_ms(&req.pcm);
    if speech_ms < crate::isolation::verdict::MIN_SPEECH_MS {
        // Dropping the hold's feed ends its stream; nothing reaches the gain, the gate or Kroko.
        drop(req.isolation_feed.lock().ok().and_then(|mut f| f.take()));
        eprintln!("[leko-voice] quiet turn dropped speech_ms={speech_ms} samples={}", req.pcm.len());
        return if cancel.load(Ordering::Relaxed) { TurnResult::Cancelled } else { TurnResult::Ignored };
    }
    let mut pcm = req.pcm.clone();
    let gain = normalize_quiet_speech(&mut pcm);
    eprintln!("[leko-voice] turn gain {gain:.4}");
    if cancel.load(Ordering::Relaxed) { return TurnResult::Cancelled; }
    let feed = req.isolation_feed.lock().ok().and_then(|mut f| f.take());
    if !isolate_turn(&mut pcm, &req.pcm, gain, feed, &req.support_dir, Some(cancel)) {
        return if cancel.load(Ordering::Relaxed) { TurnResult::Cancelled } else { TurnResult::Ignored };
    }
    let stt_at = std::time::Instant::now();
    let initial = match req.stt.transcribe_primary_cancellable(&pcm, cancel) {
        Ok(text) => text,
        Err(e) => { req.stt.finish_turn(); eprintln!("[leko-voice] stt failed stt_ms={} speech_ms={speech_ms}: {e}", stt_at.elapsed().as_millis()); return if cancel.load(Ordering::Relaxed) { TurnResult::Cancelled } else { TurnResult::Error(e) }; }
    };
    req.stt.finish_turn();
    crate::isolation::worker_client::client().send_text_verdict(crate::speaker_enrollment::ring::text_is_enrollable(&initial));
    let query = normalize_written_text(&initial);
    if cancel.load(Ordering::Relaxed) { return TurnResult::Cancelled; }
    eprintln!("[leko-voice] transcript words={} speech_ms={speech_ms}", query.split_whitespace().count());
    if query.trim().is_empty() { return TurnResult::Ignored; }
    if req.fill {
        if speech_ms < FILL_FILLER_MS && crate::speaker_enrollment::ring::is_lone_filler(&query) {
            eprintln!("[leko-voice] lone filler from a faint turn, not typed");
            return TurnResult::Ignored;
        }
        // The card mic fills the box: the words go to the pill, the AI is skipped, the pill rests.
        let _ = tx.send(TurnSignal::Transcript { turn_id, text: query });
        return TurnResult::Ignored;
    }
    let _ = tx.send(TurnSignal::Thinking { turn_id, query: query.clone() });
    if cancel.load(Ordering::Relaxed) { return TurnResult::Cancelled; }
    let mut ctx = req.ctx.clone();
    match handle_voice_turn_cancellable(req.glide.as_ref(), req.stt.as_ref(), &SilentTts, &mut ctx, &pcm, &query, &req.rules_path, &req.pill_config_path, &req.decision_log_path, Some(cancel)) {
        Ok(res) if !cancel.load(Ordering::Relaxed) => TurnResult::Completed { speech: res.speech, ctx },
        Err(e) if !cancel.load(Ordering::Relaxed) => TurnResult::Error(format!("{e:?}")),
        _ => TurnResult::Cancelled,
    }
}
