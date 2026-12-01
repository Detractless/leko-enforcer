"""Resolve engine selection, model location, and decision log path from the environment."""
from __future__ import annotations

import os
from pathlib import Path

_TTL_MIN = 45.0
_TTL_MAX = 60.0
_TTL_DEFAULT = 55.0
_VALID_ENGINES = frozenset({"deterministic", "glide"})


def _env(name: str) -> str:
    return os.environ.get(name, "")


def app_support_dir() -> Path:
    override = _env("LEKO_SUPPORT_DIR")
    if override:
        return Path(override)
    return Path.home() / "Library" / "Application Support" / "Leko"


def decision_log_path() -> Path:
    override = _env("LEKO_DECISION_LOG_PATH")
    if override:
        return Path(override)
    return app_support_dir() / "decision_log.jsonl"


def engine_name() -> str:
    name = _env("LEKO_DECISION_ENGINE").strip().lower()
    if name in _VALID_ENGINES:
        return name
    return "deterministic"


def model_dir() -> Path | None:
    override = _env("LEKO_GLIDE_MODEL_DIR")
    if override:
        return Path(override)
    return None


def ttl_seconds() -> float:
    raw = _env("LEKO_TURN_CONTEXT_TTL")
    if not raw:
        return _TTL_DEFAULT
    try:
        value = float(raw)
    except ValueError:
        return _TTL_DEFAULT
    return min(_TTL_MAX, max(_TTL_MIN, value))
