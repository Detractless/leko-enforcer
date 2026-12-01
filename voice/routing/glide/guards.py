"""Multi-turn, seal, and deterministic surface guards from the verified Pass K path."""

from __future__ import annotations

import re
from collections.abc import Callable, Mapping
from typing import Any

from .engine import choice
from .prompts import (
    CONFIRM_GUARD_OPTIONS,
    CONFIRM_GUARD_QUESTION,
    DRAFT_OPTIONS,
    RECENT_ACTION_GUARD,
    RECENT_ACTION_OPTIONS,
    RECENT_SPLIT_OPTIONS,
    RECENT_SPLIT_QUESTION,
    SEAL_CHOICE_OPTIONS,
    SEAL_GUARD_OPTIONS,
    SEAL_GUARD_QUESTION,
    SEAL_METHOD_OPTIONS,
    SEAL_POLARITY_GUARD,
    SEAL_POLARITY_OPTIONS,
)

Decider = Callable[[str, Mapping[str, str], str], dict]
QUESTION_START = re.compile(
    r"^(?:can|could|would|may|do|does|did|is|are|am|was|were|what|when|where|why|who|whom|which|whose|how)\b",
    re.IGNORECASE,
)


def _finalize(predicted: str, controlling: dict, calls: list[dict], path: str, raw: list[str]) -> dict:
    probs = controlling.get("probabilities") or {}
    result = choice(
        predicted,
        probs,
        controlling.get("margin", 1.0),
        sum(float(item.get("latency_ms", 0.0)) for item in calls),
        len(calls),
        path,
    )
    result["raw_predictions"] = raw
    result["top_probability"] = max(probs.values()) if probs else 0.0
    return result


def is_question_phrased(text: str) -> dict:
    yes = bool(QUESTION_START.match(text.strip()))
    label = "yes" if yes else "no"
    result = choice(label, {"yes": float(yes), "no": float(not yes)}, 1.0, 0.0, 0, "deterministic_surface_grammar")
    result["raw_predictions"] = []
    result["top_probability"] = 1.0
    return result


def gate0_draft(decide: Decider, text: str, question: str = "") -> dict:
    primary = decide(question, DRAFT_OPTIONS, text)
    calls = [primary]
    if primary.get("predicted") == "confirm_pending":
        guard = decide(CONFIRM_GUARD_QUESTION, CONFIRM_GUARD_OPTIONS, text)
        calls.append(guard)
        final = "confirm_pending" if guard.get("predicted") == "explicit_yes_now" else "ask_about_current_stage"
        return _finalize(final, guard, calls, "confirm_guard", [primary["predicted"], guard["predicted"]])
    return _finalize(primary["predicted"], primary, calls, "draft_classifier", [primary["predicted"]])


def gate0_recent(decide: Decider, text: str, question: str = "") -> dict:
    first = decide(RECENT_SPLIT_QUESTION, RECENT_SPLIT_OPTIONS, text)
    calls = [first]
    final = first.get("predicted")
    if final == "follow_up_on_previous":
        guard = decide(RECENT_ACTION_GUARD, RECENT_ACTION_OPTIONS, text)
        calls.append(guard)
        final = "new_unrelated_request"
        if float(first.get("margin", 0.0)) >= 0.10 and guard.get("predicted") == "action_missing_target":
            final = "follow_up_on_previous"
        return _finalize(final, guard, calls, "target_split_then_action_guard", [first["predicted"], guard["predicted"]])
    return _finalize(final, first, calls, "target_completeness_split", [first["predicted"]])


def stage_seal_choice(decide: Decider, text: str, question: str = "What seal state does the user want?") -> dict:
    primary = decide(question, SEAL_CHOICE_OPTIONS, text)
    return _finalize(primary["predicted"], primary, [primary], "single_classifier", [primary["predicted"]])


def stage_seal_method(decide: Decider, text: str, question: str = "Which sealing method does the user want?") -> dict:
    precheck = decide(SEAL_GUARD_QUESTION, SEAL_GUARD_OPTIONS, text)
    calls = [precheck]
    if precheck.get("predicted") != "actively_choosing_seal_method":
        return _finalize("none_of_these", precheck, calls, "seal_precheck_rejected", [precheck["predicted"]])
    method = decide(question, SEAL_METHOD_OPTIONS, text)
    calls.append(method)
    label = method.get("predicted")
    if label not in ("schedule_locked", "queued_delay_seal"):
        return _finalize(label, method, calls, "seal_precheck_then_method", [precheck["predicted"], label])
    guard = decide(SEAL_POLARITY_GUARD, SEAL_POLARITY_OPTIONS, text)
    calls.append(guard)
    final = label if guard.get("predicted") == "positively_requesting_lock" else "none_of_these"
    result = _finalize(final, guard, calls, "seal_precheck_method_polarity_guard", [precheck["predicted"], label, guard["predicted"]])
    return result


def needs_target_injection(
    current: Mapping[str, Any],
    last: Mapping[str, Any],
    *,
    needs_target: bool,
    target_key: str = "target",
) -> bool:
    if not needs_target:
        return False
    if str(current.get(target_key, "")).strip():
        return False
    return any(str(value).strip() for value in last.values())


def abort_pending_action(context: Any) -> None:
    clear = getattr(context, "clear_pending_action", None)
    if callable(clear):
        clear()
