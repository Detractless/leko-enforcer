use std::sync::OnceLock;

use regex::Regex;

use crate::pass_k::prompts::{
    to_options, CONFIRM_GUARD_OPTIONS, CONFIRM_GUARD_QUESTION, DRAFT_OPTIONS, RECENT_ACTION_GUARD,
    RECENT_ACTION_OPTIONS, RECENT_SPLIT_OPTIONS, RECENT_SPLIT_QUESTION, SEAL_CHOICE_OPTIONS,
    SEAL_GUARD_OPTIONS, SEAL_GUARD_QUESTION, SEAL_METHOD_OPTIONS, SEAL_POLARITY_GUARD,
    SEAL_POLARITY_OPTIONS,
};
use crate::pass_k::prompts::{FRAME_SUMMARY_CHARS, STAGE0_OPTIONS, STAGE0_QUESTION};
use crate::pass_k::stages::{outcome, route_turn, TurnRouteOutcome};
use crate::scoring::Scorer;
use crate::types::{ChoiceRequest, ChoiceResult, DecisionError};

/// A Stage 0 follow-up label must lead its runner-up by this much; less counts as a new topic.
pub const STAGE0_LEAD: f64 = 0.20;

/// Routes one turn with an optional open frame. No frame (or an empty one) routes exactly as
/// `route_turn` does. With a frame, Stage 0 asks whether the words answer or change the open
/// item; a sure answer returns `follow_up`, and a new topic or an unsure answer goes through
/// the first-turn router with the words alone.
pub fn route_turn_in_frame(scorer: &dyn Scorer, frame: Option<&str>, text: &str) -> Result<TurnRouteOutcome, DecisionError> {
    let Some(summary) = frame.map(str::trim).filter(|s| !s.is_empty()) else {
        return route_turn(scorer, text, "tier1_outcome", "");
    };
    let summary: String = summary.chars().take(FRAME_SUMMARY_CHARS).collect();
    let state = format!("Open: {summary}\nLatest words: {}", text.trim());
    let s0 = score_gate(scorer, &state, STAGE0_QUESTION, STAGE0_OPTIONS)?;
    if s0.predicted != "new_topic" && s0.margin >= STAGE0_LEAD {
        let mut out = outcome("follow_up", "stage0_follow_up", 1, s0.latency_ms);
        out.stage0 = s0.predicted;
        return Ok(out);
    }
    let mut out = route_turn(scorer, text, "tier1_outcome", "")?;
    out.calls += 1;
    out.latency_ms += s0.latency_ms;
    out.stage0 = "new_topic".to_string();
    Ok(out)
}

fn question_start_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)^(?:can|could|would|may|do|does|did|is|are|am|was|were|what|when|where|why|who|whom|which|whose|how)\b",
        )
        .expect("valid question regex")
    })
}

pub fn is_question_phrased(text: &str) -> bool {
    question_start_regex().is_match(text.trim())
}

pub fn score_gate(
    scorer: &dyn Scorer,
    state: &str,
    question: &str,
    options: &[(&str, &str)],
) -> Result<ChoiceResult, DecisionError> {
    scorer.score_choice(&ChoiceRequest {
        state: state.to_string(),
        instructions: question.to_string(),
        options: to_options(options),
    })
}

pub fn gate0_draft(
    scorer: &dyn Scorer,
    text: &str,
    question: &str,
) -> Result<(String, f64, usize), DecisionError> {
    let primary = score_gate(scorer, text, question, DRAFT_OPTIONS)?;
    let mut latency = primary.latency_ms;
    if primary.predicted == "confirm_pending" {
        let guard = score_gate(scorer, text, CONFIRM_GUARD_QUESTION, CONFIRM_GUARD_OPTIONS)?;
        latency += guard.latency_ms;
        let final_label = if guard.predicted == "explicit_yes_now" {
            "confirm_pending"
        } else {
            "ask_about_current_stage"
        };
        return Ok((final_label.to_string(), latency, 2));
    }
    Ok((primary.predicted, latency, 1))
}

pub fn gate0_recent(
    scorer: &dyn Scorer,
    text: &str,
) -> Result<(String, f64, usize), DecisionError> {
    let first = score_gate(scorer, text, RECENT_SPLIT_QUESTION, RECENT_SPLIT_OPTIONS)?;
    let mut latency = first.latency_ms;
    if first.predicted == "follow_up_on_previous" {
        let guard = score_gate(scorer, text, RECENT_ACTION_GUARD, RECENT_ACTION_OPTIONS)?;
        latency += guard.latency_ms;
        let final_label = if first.margin >= 0.10 && guard.predicted == "action_missing_target" {
            "follow_up_on_previous"
        } else {
            "new_unrelated_request"
        };
        return Ok((final_label.to_string(), latency, 2));
    }
    Ok((first.predicted, latency, 1))
}

pub fn stage_seal_choice(
    scorer: &dyn Scorer,
    text: &str,
    question: &str,
) -> Result<(String, f64, usize), DecisionError> {
    let q = if question.is_empty() {
        "What seal state does the user want?"
    } else {
        question
    };
    let primary = score_gate(scorer, text, q, SEAL_CHOICE_OPTIONS)?;
    Ok((primary.predicted, primary.latency_ms, 1))
}

pub fn stage_seal_method(
    scorer: &dyn Scorer,
    text: &str,
    question: &str,
) -> Result<(String, f64, usize), DecisionError> {
    let precheck = score_gate(scorer, text, SEAL_GUARD_QUESTION, SEAL_GUARD_OPTIONS)?;
    let mut latency = precheck.latency_ms;
    if precheck.predicted != "actively_choosing_seal_method" {
        return Ok(("none_of_these".to_string(), latency, 1));
    }
    let q = if question.is_empty() {
        "Which sealing method does the user want?"
    } else {
        question
    };
    let method = score_gate(scorer, text, q, SEAL_METHOD_OPTIONS)?;
    latency += method.latency_ms;
    if method.predicted != "schedule_locked" && method.predicted != "queued_delay_seal" {
        return Ok((method.predicted, latency, 2));
    }
    let guard = score_gate(scorer, text, SEAL_POLARITY_GUARD, SEAL_POLARITY_OPTIONS)?;
    latency += guard.latency_ms;
    let final_label = if guard.predicted == "positively_requesting_lock" {
        method.predicted
    } else {
        "none_of_these".to_string()
    };
    Ok((final_label, latency, 3))
}
