"""Zero-millisecond pivot detection and payload stripping from the verified Pass K path."""

from __future__ import annotations

import re
from typing import Any

from .prompts import FILLER_WORDS, PIVOT_CUES, STAGE_CANCELS, STANDALONE_CANCELS


def extract_post_pivot_payload(text: str) -> dict[str, Any] | None:
    """Return a pivot description with the clean payload, or None when no pivot applies."""
    normalized = re.sub(r"[.!?,;:'\"`()]+", " ", text.lower())
    normalized = re.sub(r"\s+", " ", normalized).strip()
    normalized = re.sub(r"^(?:(?:uh+|um+|hmm+|hm|erm|well|please)[, ]+)+", "", normalized)
    if normalized in STANDALONE_CANCELS:
        return {
            "pivot_detected": True,
            "standalone_cancel": True,
            "cue": normalized,
            "final_payload": "",
        }
    candidates = []
    for pattern in PIVOT_CUES:
        for match in pattern.finditer(text):
            preceding = re.findall(r"[\w]+(?:['’][\w]+)?", text[: match.start()], re.UNICODE)
            meaningful = [word for word in preceding if word.lower() not in FILLER_WORDS]
            if len(meaningful) >= 2:
                candidates.append(match)
    if not candidates:
        return None
    last = max(candidates, key=lambda match: match.start())
    payload = text[last.end() :].lstrip(" \t-\u2013\u2014,:;.'\"")
    return {
        "pivot_detected": True,
        "standalone_cancel": False,
        "cue": last.group(0),
        "offset": last.start(),
        "final_payload": payload,
    }


def is_stage_cancel(payload: str) -> bool:
    return payload.strip().lower().strip(" .!?") in STAGE_CANCELS


def with_payload(text: str, payload: str) -> str:
    return (
        f'Full utterance: "{text}"\n'
        f'Clean final request after discarding earlier taken-back words: "{payload}"\n'
        f"User: {payload}"
    )
