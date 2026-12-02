use crate::pass_k::guards::{score_gate, stage_seal_choice};
use crate::pass_k::pivot::{is_stage_cancel, with_payload};
use crate::pass_k::prompts::{
    INFO_ROUTE_OPTIONS, INFO_ROUTE_QUESTION, REVERSAL_OPTIONS, REVERSAL_QUESTION,
};
use crate::pass_k::stages::{outcome, scope_tier1, TurnRouteOutcome};
use crate::scoring::Scorer;
use crate::types::DecisionError;

/// Route a mid-utterance pivot utterance through reversal intent and optional downstream gates.
pub fn route_pivot(
    scorer: &dyn Scorer,
    utterance: &str,
    payload: &str,
    gate: &str,
    question: &str,
) -> Result<TurnRouteOutcome, DecisionError> {
    if payload.trim().is_empty() {
        let mut out = outcome(
            "gibberish_or_aborted",
            "pivot_empty_payload_immediate_exit",
            0,
            0.0,
        );
        out.pivot_detected = true;
        out.final_payload = Some(payload.to_string());
        return Ok(out);
    }
    if gate == "stage_seal_choice" && is_stage_cancel(payload) {
        let mut out = outcome(
            "gibberish_or_aborted",
            "pivot_stage_explicit_cancel_immediate_exit",
            0,
            0.0,
        );
        out.pivot_detected = true;
        out.final_payload = Some(payload.to_string());
        return Ok(out);
    }
    let reversal_state = format!(
        "Full utterance: \"{utterance}\"\nClean final request after discarding earlier taken-back words: \"{payload}\""
    );
    let reversal = score_gate(scorer, &reversal_state, REVERSAL_QUESTION, REVERSAL_OPTIONS)?;
    if gate == "stage_seal_choice" {
        let routed = with_payload(utterance, payload);
        let (pred, lat, calls) = stage_seal_choice(scorer, &routed, question)?;
        let mut out = outcome(
            pred,
            "pivot_stage_seal_direct_payload",
            1 + calls,
            reversal.latency_ms + lat,
        );
        out.pivot_detected = true;
        out.final_payload = Some(payload.to_string());
        return Ok(out);
    }
    if reversal.predicted == "final_abort_or_keep_as_is" {
        let mut out = outcome(
            "gibberish_or_aborted",
            "pivot_abort_immediate_exit",
            1,
            reversal.latency_ms,
        );
        out.pivot_detected = true;
        out.weak_moment_abort = true;
        out.final_payload = Some(payload.to_string());
        return Ok(out);
    }
    let routed = with_payload(utterance, payload);
    let mut out = if reversal.predicted == "final_wants_info_or_talk" {
        let info = score_gate(scorer, &routed, INFO_ROUTE_QUESTION, INFO_ROUTE_OPTIONS)?;
        outcome(
            info.predicted,
            "pivot_read_only_or_talk",
            2,
            reversal.latency_ms + info.latency_ms,
        )
    } else {
        let mut inner = scope_tier1(scorer, &routed, payload)?;
        inner.path = format!("pivot_then_{}", inner.path);
        inner.calls += 1;
        inner.latency_ms += reversal.latency_ms;
        inner
    };
    out.pivot_detected = true;
    out.final_payload = Some(payload.to_string());
    Ok(out)
}
