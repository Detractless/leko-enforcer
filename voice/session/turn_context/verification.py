"""Verification policy and rotating complete-sentence confirmation styles."""

from __future__ import annotations

from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from .context import TurnContext


STYLES: dict[str, str] = {
    "A": "Please confirm that you want me to do this now, since it can only be done once.",
    "B": "This action takes effect immediately and cannot be undone, so please tell me to go ahead if you want it.",
    "C": "Before I carry out this one time action, please confirm that you want me to proceed.",
}


def should_verify(
    intent: str,
    *,
    margin: float,
    question_phrased: bool = False,
    high_impact: bool = False,
    low_risk: bool = False,
    aborted: bool = False,
    vague: bool = False,
) -> bool:
    del intent
    if aborted or low_risk:
        return False
    return high_impact or question_phrased or vague or margin < 0.20


def next_style(ctx: TurnContext) -> str:
    keys = ("A", "B", "C")
    previous = ctx.last_verification_style
    index = keys.index(previous) if previous in keys else -1
    key = keys[(index + 1) % len(keys)]
    ctx.last_verification_style = key
    return STYLES[key]
