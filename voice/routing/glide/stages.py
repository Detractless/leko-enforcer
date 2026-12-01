"""The verified Pass K decision pipeline, ported to a plug-in DecisionEngine."""

from __future__ import annotations

from collections.abc import Callable, Mapping
from typing import Any

from . import prompts
from .engine import choice
from .guards import (
    gate0_draft,
    gate0_recent,
    is_question_phrased,
    stage_seal_choice,
    stage_seal_method,
)
from .pivot import extract_post_pivot_payload, is_stage_cancel, with_payload

Decider = Callable[[str, Mapping[str, str], str], dict]
SPLIT_FINAL = {
    "unsupported_feature_request": "unsupported_feature_request",
    "emotional_venting_or_hyperbole": "conversation_or_help",
    "gibberish_or_aborted": "gibberish_or_aborted",
}


def _probe(decide: Decider, gate: str, text: str) -> dict:
    return decide(prompts.GATE_QUESTIONS[gate], prompts.TIER2_OPTIONS[gate], text)


def _latency(*results: dict) -> float:
    return sum(float(result.get("latency_ms", 0.0)) for result in results if result)


def _calls(*results: dict) -> int:
    return sum(int(result.get("calls", 0)) for result in results if result)


def run_post_split(decide: Decider, text: str) -> dict:
    result = decide(prompts.SPLIT_QUESTION, prompts.SPLIT_OPTIONS, text)
    final = SPLIT_FINAL.get(result.get("predicted"), result.get("predicted", "gibberish_or_aborted"))
    return {
        "predicted": final,
        "path": "unsupported_venting_gibberish_split",
        "post_split": result,
        "needs_stt_retry": final == "gibberish_or_aborted",
        "skip_stt_retry": final != "gibberish_or_aborted",
        "latency_ms": result["latency_ms"],
        "calls": result["calls"],
        "loopback": False,
    }


def verified_tier1(decide: Decider, text: str, scope: dict) -> dict:
    primary = decide(prompts.TIER1_QUESTION, prompts.TIER1_OPTIONS, text)
    probabilities = primary.get("probabilities") or prompts.TIER1_OPTIONS
    labels = sorted(probabilities, key=probabilities.get, reverse=True)
    if not labels:
        labels = list(prompts.TIER1_OPTIONS)
    top_two = labels[:2]
    first = _probe(decide, prompts.BRANCH_GATE[labels[0]], text)
    probes: dict[str, dict] = {labels[0]: first}
    loopback = float(primary.get("margin", 0.0)) < 0.20 or first.get("predicted") == "none_of_these"
    if loopback and len(top_two) > 1:
        probes[top_two[1]] = _probe(decide, prompts.BRANCH_GATE[top_two[1]], text)
    concrete = [
        label
        for label in top_two
        if label in probes and probes[label].get("predicted") != "none_of_these"
    ]
    if not concrete:
        open_ended = (
            primary.get("predicted") == "conversation_or_help"
            and float(probabilities.get("conversation_or_help", 0.0)) >= 0.85
            and float(scope.get("probabilities", {}).get("in_scope_blocker_or_habits", 0.0)) >= 0.90
        )
        base = {
            "tier1": primary,
            "tier2_probes": probes,
            "top_two": top_two,
            "selected_tier1_branch": None,
            "capability_guard": None,
            "literal_guard": None,
            "loopback": len(probes) > 1,
        }
        if open_ended:
            return {
                **base,
                "predicted": "conversation_or_help",
                "path": "tier1_strong_conversation_dual_none",
                "latency_ms": _latency(primary, *probes.values()),
                "calls": 1 + len(probes),
            }
        split = run_post_split(decide, text)
        return {
            **base,
            **split,
            "latency_ms": _latency(primary, *probes.values(), split),
            "calls": 1 + len(probes) + split["calls"],
        }
    selected = labels[0] if labels[0] in concrete else concrete[0]
    if len(concrete) == 2:
        margin_a = float(probes[labels[0]].get("margin", 0.0))
        margin_b = float(probes[labels[1]].get("margin", 0.0))
        if abs(margin_a - margin_b) >= 0.15:
            selected = labels[0] if margin_a > margin_b else labels[1]
    elif len(probes) == 2:
        selected = concrete[0]
    final = selected
    capability = None
    if selected == "change_state" and is_question_phrased(text).get("predicted") == "yes":
        capability = decide(prompts.CAPABILITY_QUESTION, prompts.CAPABILITY_OPTIONS, text)
        if capability.get("predicted") == "ask_general_capability":
            tier2c = probes.get("conversation_or_help")
            if tier2c is None:
                tier2c = _probe(decide, "tier2c_conversation_or_help", text)
                probes["conversation_or_help"] = tier2c
            if tier2c.get("predicted") != "none_of_these":
                final = "conversation_or_help"
            else:
                tier2a = probes.get("change_state")
                if tier2a is None:
                    tier2a = _probe(decide, "tier2a_change_state", text)
                    probes["change_state"] = tier2a
                final = "change_state" if tier2a.get("predicted") == "request_pass" else "conversation_or_help"
    literal_guard = None
    scope_margin = float(scope.get("margin", 0.0))
    tier1_margin = float(primary.get("margin", 0.0))
    tier2a_margin = float(probes.get("change_state", {}).get("margin", 1.0))
    borderline = scope_margin < 0.20 or tier1_margin < 0.45 or tier2a_margin < 0.15
    if final == "change_state" and borderline:
        literal_guard = decide(prompts.LITERAL_GUARD_QUESTION, prompts.LITERAL_GUARD_OPTIONS, text)
        if literal_guard.get("predicted") == "hyperbole_venting_or_bargaining":
            final = "conversation_or_help"
    return {
        "predicted": final,
        "path": "tier1_top2_tier2_loopback" if len(probes) > 1 else "tier1_tier2_verified",
        "tier1": primary,
        "tier2_probes": probes,
        "top_two": top_two,
        "selected_tier1_branch": selected,
        "post_split": None,
        "capability_guard": capability,
        "literal_guard": literal_guard,
        "weak_moment_abort": False,
        "needs_stt_retry": False,
        "skip_stt_retry": False,
        "loopback": len(probes) > 1,
        "latency_ms": _latency(primary, *probes.values(), capability, literal_guard),
        "calls": 1 + len(probes) + (1 if capability else 0) + (1 if literal_guard else 0),
    }


def scope_tier1(decide: Decider, text: str) -> dict:
    scope = decide(prompts.SCOPE_QUESTION, prompts.SCOPE_OPTIONS, text)
    out_probability = float(scope.get("probabilities", {}).get("out_of_scope_or_gibberish", 0.0))
    if out_probability > 0.50:
        split = run_post_split(decide, text)
        return {
            **split,
            "scope_gate": scope,
            "tier1": None,
            "tier2_probes": {},
            "capability_guard": None,
            "literal_guard": None,
            "latency_ms": _latency(scope, split),
            "calls": 1 + split["calls"],
        }
    result = verified_tier1(decide, text, scope)
    return {
        **result,
        "scope_gate": scope,
        "latency_ms": _latency(scope, result),
        "calls": 1 + result["calls"],
    }


def route_pivot(decide: Decider, text: str, pivot: dict[str, Any], gate: str = "", question: str = "") -> dict:
    payload = pivot.get("final_payload", "")
    if not payload.strip():
        return {
            "predicted": "gibberish_or_aborted",
            "path": "pivot_empty_payload_immediate_exit",
            "final_payload": payload,
            "pivot_detected": True,
            "weak_moment_abort": False,
            "loopback": False,
            "latency_ms": 0.0,
            "calls": 0,
        }
    if gate == "stage_seal_choice" and is_stage_cancel(payload):
        return {
            "predicted": "gibberish_or_aborted",
            "path": "pivot_stage_explicit_cancel_immediate_exit",
            "final_payload": payload,
            "pivot_detected": True,
            "weak_moment_abort": False,
            "loopback": False,
            "latency_ms": 0.0,
            "calls": 0,
        }
    reversal = decide(prompts.REVERSAL_QUESTION, prompts.REVERSAL_OPTIONS, with_payload(text, payload))
    if gate == "stage_seal_choice":
        stage = stage_seal_choice(decide, payload, question)
        return {
            **stage,
            "path": "pivot_stage_seal_direct_payload",
            "reversal_intent": reversal,
            "final_payload": payload,
            "pivot_detected": True,
            "loopback": False,
            "latency_ms": _latency(reversal, stage),
            "calls": 1 + stage["calls"],
        }
    if reversal.get("predicted") == "final_abort_or_keep_as_is":
        return {
            "predicted": "gibberish_or_aborted",
            "path": "pivot_abort_immediate_exit",
            "reversal_intent": reversal,
            "final_payload": payload,
            "pivot_detected": True,
            "weak_moment_abort": True,
            "loopback": False,
            "latency_ms": reversal["latency_ms"],
            "calls": 1,
        }
    routed = with_payload(text, payload)
    if reversal.get("predicted") == "final_wants_info_or_talk":
        info = decide(prompts.INFO_ROUTE_QUESTION, prompts.INFO_ROUTE_OPTIONS, routed)
        result = {
            "predicted": info["predicted"],
            "path": "pivot_read_only_or_talk",
            "info_route": info,
            "loopback": False,
            "latency_ms": _latency(reversal, info),
            "calls": 2,
        }
    else:
        result = scope_tier1(decide, routed)
        result["path"] = "pivot_then_" + result["path"]
        result["latency_ms"] = _latency(reversal, result)
        result["calls"] = 1 + result["calls"]
    return {
        **result,
        "reversal_intent": reversal,
        "final_payload": payload,
        "pivot_detected": True,
        "weak_moment_abort": False,
    }


def _run_gate(decide: Decider, text: str, gate: str, question: str) -> dict:
    if gate == "gate0_draft":
        return gate0_draft(decide, text, question)
    if gate == "gate0_recent":
        return gate0_recent(decide, text, question)
    if gate == "stage_seal_choice":
        return stage_seal_choice(decide, text, question)
    if gate == "stage_seal_method":
        return stage_seal_method(decide, text, question)
    return is_question_phrased(text)


def route_turn(
    decide: Decider,
    text: str,
    gate: str = "tier1_outcome",
    question: str = "",
) -> dict:
    eligible = gate in ("tier1_outcome", "stage_seal_choice", "gate0_draft", "gate0_recent")
    pivot = extract_post_pivot_payload(text) if eligible else None
    if pivot and pivot.get("standalone_cancel"):
        result = {
            "predicted": "gibberish_or_aborted",
            "path": "standalone_cancel_immediate_exit",
            "weak_moment_abort": False,
            "loopback": False,
            "latency_ms": 0.0,
            "calls": 0,
        }
    elif pivot:
        result = route_pivot(decide, text, pivot, gate, question)
    elif gate == "tier1_outcome":
        result = scope_tier1(decide, text)
    else:
        result = _run_gate(decide, text, gate, question)
    result["pivot_detected"] = bool(pivot)
    result.setdefault("weak_moment_abort", False)
    result.setdefault("needs_stt_retry", False)
    result.setdefault("skip_stt_retry", False)
    return result
