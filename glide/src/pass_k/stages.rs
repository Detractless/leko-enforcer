use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::pass_k::guards::{
    gate0_draft, gate0_recent, is_question_phrased, score_gate, stage_seal_choice, stage_seal_method,
};
use crate::pass_k::pivot::extract_post_pivot_payload;
use crate::pass_k::pivot_route::route_pivot;
use crate::pass_k::prompts::{
    tier2_for_branch, CAPABILITY_OPTIONS, CAPABILITY_QUESTION, LITERAL_GUARD_OPTIONS,
    LITERAL_GUARD_QUESTION, SCOPE_OPTIONS, SCOPE_QUESTION, SPLIT_OPTIONS, SPLIT_QUESTION,
    TIER1_OPTIONS, TIER1_QUESTION,
};
use crate::scoring::Scorer;
use crate::types::{ChoiceResult, DecisionError};

/// Full Pass K routing decision returned for one turn or gate.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurnRouteOutcome {
    pub predicted: String,
    pub path: String,
    pub pivot_detected: bool,
    pub weak_moment_abort: bool,
    pub needs_stt_retry: bool,
    pub skip_stt_retry: bool,
    pub loopback: bool,
    pub calls: usize,
    pub latency_ms: f64,
    #[serde(default)]
    pub final_payload: Option<String>,
    /// The winning Tier 2 label (such as `create_rule` or `explain_term`), empty when no Tier 2
    /// probe picked one.
    #[serde(default)]
    pub sub_label: String,
    /// The Stage 0 label when a frame was open (`answers_question`, `changes_current` or
    /// `new_topic`), empty on a first turn.
    #[serde(default)]
    pub stage0: String,
}

pub(crate) fn outcome(
    predicted: impl Into<String>,
    path: impl Into<String>,
    calls: usize,
    latency_ms: f64,
) -> TurnRouteOutcome {
    TurnRouteOutcome {
        predicted: predicted.into(),
        path: path.into(),
        pivot_detected: false,
        weak_moment_abort: false,
        needs_stt_retry: false,
        skip_stt_retry: false,
        loopback: false,
        calls,
        latency_ms,
        final_payload: None,
        sub_label: String::new(),
        stage0: String::new(),
    }
}

fn probe_branch(scorer: &dyn Scorer, branch: &str, text: &str) -> Result<ChoiceResult, DecisionError> {
    let (q, opts) = tier2_for_branch(branch).ok_or_else(|| {
        DecisionError::InvalidInput(format!("unknown Tier 1 branch: {branch}"))
    })?;
    score_gate(scorer, text, q, opts)
}

pub fn run_post_split(scorer: &dyn Scorer, text: &str) -> Result<TurnRouteOutcome, DecisionError> {
    let res = score_gate(scorer, text, SPLIT_QUESTION, SPLIT_OPTIONS)?;
    let predicted = match res.predicted.as_str() {
        "unsupported_feature_request" => "unsupported_feature_request",
        "emotional_venting_or_hyperbole" => "conversation_or_help",
        _ => "gibberish_or_aborted",
    };
    let mut out = outcome(predicted, "unsupported_venting_gibberish_split", 1, res.latency_ms);
    out.needs_stt_retry = predicted == "gibberish_or_aborted";
    out.skip_stt_retry = predicted != "gibberish_or_aborted";
    Ok(out)
}

pub fn verified_tier1(
    scorer: &dyn Scorer,
    state: &str,
    utterance: &str,
    scope: &ChoiceResult,
) -> Result<TurnRouteOutcome, DecisionError> {
    let primary = score_gate(scorer, state, TIER1_QUESTION, TIER1_OPTIONS)?;
    let mut latency = primary.latency_ms;
    let mut calls = 1usize;

    let mut labels: Vec<(String, f64)> = primary
        .probabilities
        .iter()
        .map(|(k, &v)| (k.clone(), v))
        .collect();
    labels.sort_by(|a, b| b.1.total_cmp(&a.1));
    let top_two: Vec<String> = labels.iter().take(2).map(|(k, _)| k.clone()).collect();

    let first = probe_branch(scorer, &top_two[0], state)?;
    latency += first.latency_ms;
    calls += 1;
    let mut probes: BTreeMap<String, ChoiceResult> = BTreeMap::new();
    probes.insert(top_two[0].clone(), first.clone());

    let loopback = primary.margin < 0.20 || first.predicted == "none_of_these";
    if loopback && top_two.len() > 1 {
        let second = probe_branch(scorer, &top_two[1], state)?;
        latency += second.latency_ms;
        calls += 1;
        probes.insert(top_two[1].clone(), second);
    }

    let concrete: Vec<String> = top_two
        .iter()
        .filter(|lbl| {
            probes
                .get(*lbl)
                .map(|p| p.predicted != "none_of_these")
                .unwrap_or(false)
        })
        .cloned()
        .collect();

    if concrete.is_empty() {
        let conv_prob = primary
            .probabilities
            .get("conversation_or_help")
            .copied()
            .unwrap_or(0.0);
        let in_scope_prob = scope
            .probabilities
            .get("in_scope_blocker_or_habits")
            .copied()
            .unwrap_or(0.0);
        if primary.predicted == "conversation_or_help" && conv_prob >= 0.85 && in_scope_prob >= 0.90 {
            let mut out = outcome(
                "conversation_or_help",
                "tier1_strong_conversation_dual_none",
                calls,
                latency,
            );
            out.loopback = probes.len() > 1;
            return Ok(out);
        }
        let mut split = run_post_split(scorer, state)?;
        split.calls += calls;
        split.latency_ms += latency;
        split.loopback = probes.len() > 1;
        return Ok(split);
    }

    let mut selected = if concrete.contains(&top_two[0]) {
        top_two[0].clone()
    } else {
        concrete[0].clone()
    };
    if concrete.len() == 2 && top_two.len() == 2 {
        let ma = probes[&top_two[0]].margin;
        let mb = probes[&top_two[1]].margin;
        if (ma - mb).abs() >= 0.15 {
            selected = if ma > mb {
                top_two[0].clone()
            } else {
                top_two[1].clone()
            };
        }
    } else if probes.len() == 2 {
        selected = concrete[0].clone();
    }

    let mut final_label = selected.clone();
    if selected == "change_state" && is_question_phrased(utterance) {
        let cap = score_gate(scorer, state, CAPABILITY_QUESTION, CAPABILITY_OPTIONS)?;
        latency += cap.latency_ms;
        calls += 1;
        if cap.predicted == "ask_general_capability" {
            if !probes.contains_key("conversation_or_help") {
                let t2c = probe_branch(scorer, "conversation_or_help", state)?;
                latency += t2c.latency_ms;
                calls += 1;
                probes.insert("conversation_or_help".to_string(), t2c);
            }
            if probes["conversation_or_help"].predicted != "none_of_these" {
                final_label = "conversation_or_help".to_string();
            } else {
                if !probes.contains_key("change_state") {
                    let t2a = probe_branch(scorer, "change_state", state)?;
                    latency += t2a.latency_ms;
                    calls += 1;
                    probes.insert("change_state".to_string(), t2a);
                }
                final_label = if probes["change_state"].predicted == "request_pass" {
                    "change_state".to_string()
                } else {
                    "conversation_or_help".to_string()
                };
            }
        }
    }

    let tier2a_margin = probes
        .get("change_state")
        .map(|r| r.margin)
        .unwrap_or(1.0);
    let borderline = scope.margin < 0.20 || primary.margin < 0.45 || tier2a_margin < 0.15;
    if final_label == "change_state" && borderline {
        let lit = score_gate(scorer, state, LITERAL_GUARD_QUESTION, LITERAL_GUARD_OPTIONS)?;
        latency += lit.latency_ms;
        calls += 1;
        if lit.predicted == "hyperbole_venting_or_bargaining" {
            final_label = "conversation_or_help".to_string();
        }
    }

    let path = if probes.len() > 1 {
        "tier1_top2_tier2_loopback"
    } else {
        "tier1_tier2_verified"
    };
    let sub_label = probes.get(&final_label).map(|p| p.predicted.clone()).filter(|l| l != "none_of_these");
    let mut out = outcome(final_label, path, calls, latency);
    out.loopback = probes.len() > 1;
    out.sub_label = sub_label.unwrap_or_default();
    Ok(out)
}

pub fn scope_tier1(
    scorer: &dyn Scorer,
    state: &str,
    utterance: &str,
) -> Result<TurnRouteOutcome, DecisionError> {
    let scope = score_gate(scorer, state, SCOPE_QUESTION, SCOPE_OPTIONS)?;
    let out_prob = scope
        .probabilities
        .get("out_of_scope_or_gibberish")
        .copied()
        .unwrap_or(0.0);
    if out_prob > 0.50 {
        let mut split = run_post_split(scorer, state)?;
        split.calls += 1;
        split.latency_ms += scope.latency_ms;
        return Ok(split);
    }
    let mut res = verified_tier1(scorer, state, utterance, &scope)?;
    res.calls += 1;
    res.latency_ms += scope.latency_ms;
    Ok(res)
}

/// Route one voice turn with separate `state` context and `utterance` text.
pub fn route_turn_with_state(
    scorer: &dyn Scorer,
    state: &str,
    utterance: &str,
    gate: &str,
    question: &str,
) -> Result<TurnRouteOutcome, DecisionError> {
    let eligible = matches!(gate, "tier1_outcome" | "stage_seal_choice");
    let pivot = if eligible {
        extract_post_pivot_payload(utterance)
    } else {
        None
    };
    if let Some(p) = pivot {
        if p.standalone_cancel {
            let mut out = outcome(
                "gibberish_or_aborted",
                "standalone_cancel_immediate_exit",
                0,
                0.0,
            );
            out.pivot_detected = true;
            return Ok(out);
        }
        return route_pivot(scorer, utterance, &p.final_payload, gate, question);
    }
    match gate {
        "tier1_outcome" => scope_tier1(scorer, state, utterance),
        "gate0_draft" => {
            let (pred, lat, calls) = gate0_draft(scorer, state, question)?;
            Ok(outcome(pred, "draft_guard", calls, lat))
        }
        "gate0_recent" => {
            let (pred, lat, calls) = gate0_recent(scorer, state)?;
            Ok(outcome(pred, "recent_guard", calls, lat))
        }
        "stage_seal_choice" => {
            let (pred, lat, calls) = stage_seal_choice(scorer, state, question)?;
            Ok(outcome(pred, "stage_seal_choice", calls, lat))
        }
        "stage_seal_method" => {
            let (pred, lat, calls) = stage_seal_method(scorer, state, question)?;
            Ok(outcome(pred, "stage_seal_method", calls, lat))
        }
        "tier2a_change_state" | "tier2b_inspect_state" | "tier2c_conversation_or_help" => {
            let res = probe_branch(scorer, gate, state)?;
            let mut out = outcome(res.predicted.clone(), gate, 1, res.latency_ms);
            out.sub_label = res.predicted;
            Ok(out)
        }
        _ => {
            let label = if is_question_phrased(utterance) { "yes" } else { "no" };
            Ok(outcome(label, "deterministic_surface_grammar", 0, 0.0))
        }
    }
}

/// Route one voice turn where `text` is both state and utterance.
pub fn route_turn(
    scorer: &dyn Scorer,
    text: &str,
    gate: &str,
    question: &str,
) -> Result<TurnRouteOutcome, DecisionError> {
    route_turn_with_state(scorer, text, text, gate, question)
}
