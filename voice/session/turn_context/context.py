"""In-memory state for one speech turn, with a bounded time to live."""

from __future__ import annotations

import time
from dataclasses import dataclass, field


@dataclass
class TurnContext:
    last_assistant_reply: str = ""
    last_entities: dict = field(default_factory=dict)
    active_draft: dict | None = None
    pending_action: dict | None = None
    last_verification_style: str = ""
    expires_at: float = 0.0

    def note_reply(
        self,
        text: str,
        entities: dict | None = None,
        ttl: float | None = None,
    ) -> None:
        from voice.routing.glide import config

        self.last_assistant_reply = text
        if entities is not None:
            self.last_entities = entities
        if ttl is None:
            ttl = config.ttl_seconds()
        self.expires_at = time.monotonic() + ttl

    def is_expired(self, now: float | None = None) -> bool:
        if now is None:
            now = time.monotonic()
        return now >= self.expires_at

    def expire(self, now: float | None = None) -> bool:
        if not self.is_expired(now):
            return False
        self.last_assistant_reply = ""
        self.last_entities = {}
        self.active_draft = None
        self.pending_action = None
        self.last_verification_style = ""
        self.expires_at = 0.0
        return True

    def clear_pending_action(self) -> None:
        self.pending_action = None

    def clear_active_draft(self) -> None:
        self.active_draft = None


_CURRENT: TurnContext | None = None


def get_turn_context() -> TurnContext:
    global _CURRENT
    if _CURRENT is None:
        _CURRENT = TurnContext()
    return _CURRENT


def reset_turn_context() -> None:
    global _CURRENT
    _CURRENT = None


_DECISION_ENGINE = None
_RETRY_FN = None
_CURRENT_AUDIO = None


def set_decision_engine(engine) -> None:
    global _DECISION_ENGINE
    _DECISION_ENGINE = engine


def set_retry_fn(fn) -> None:
    global _RETRY_FN
    _RETRY_FN = fn


def note_audio(audio) -> None:
    global _CURRENT_AUDIO
    _CURRENT_AUDIO = audio


def reset_for_tests() -> None:
    global _DECISION_ENGINE, _RETRY_FN, _CURRENT_AUDIO
    _DECISION_ENGINE = None
    _RETRY_FN = default_retry_fn
    _CURRENT_AUDIO = None
    reset_turn_context()


def default_retry_fn(audio, text: str) -> str:
    from voice.stt.parakeet_fallback import maybe_retry_with_parakeet

    return maybe_retry_with_parakeet(audio, text)


_RETRY_FN = default_retry_fn


def _gate_for(state, ctx: TurnContext) -> str:
    if getattr(state, "pending", None) or ctx.active_draft:
        return "gate0_draft"
    if ctx.last_entities:
        return "gate0_recent"
    return "tier1_outcome"


def _retry_once(text: str) -> str:
    if _RETRY_FN is None or _CURRENT_AUDIO is None:
        return text
    try:
        retried = _RETRY_FN(_CURRENT_AUDIO, text)
    except Exception:
        return text
    if isinstance(retried, str) and retried.strip() and retried.strip() != text.strip():
        return retried
    return text


def route(query, state, payload, fallback_intent):
    """Run the pipeline only when GLiDE or an injected engine is selected."""
    from voice.routing.glide import config as glide_config
    from voice.routing.glide import decision_log as glide_log
    from voice.routing.glide import engine as glide_engine
    from voice.routing.glide import stages

    if glide_config.engine_name() == "deterministic" and _DECISION_ENGINE is None:
        return fallback_intent(query, state, payload)
    engine = glide_engine.get_engine(_DECISION_ENGINE)
    decide = glide_engine.make_decider(engine)
    ctx = get_turn_context()
    gate = _gate_for(state, ctx)
    result = stages.route_turn(decide, query, gate, payload)
    if result.get("weak_moment_abort"):
        ctx.clear_pending_action()
    elif result.get("needs_stt_retry"):
        query = _retry_once(query)
    probabilities = {}
    for key in ("scope_gate", "tier1"):
        if isinstance(result.get(key), dict):
            probabilities = result[key].get("probabilities", {})
            break
    glide_log.append_decision(
        {
            "utterance": query,
            "engine": getattr(engine, "name", "unknown"),
            "probabilities": probabilities,
            "latency_ms": result.get("latency_ms", 0.0),
            "outcome": result.get("predicted"),
            "path": result.get("path"),
            "gate": gate,
            "pivot_detected": result.get("pivot_detected", False),
            "weak_moment_abort": result.get("weak_moment_abort", False),
            "needs_stt_retry": result.get("needs_stt_retry", False),
        }
    )
    if result.get("weak_moment_abort"):
        return None
    return fallback_intent(query, state, payload)
