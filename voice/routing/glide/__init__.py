"""Lightweight entry point for the GLiDE routing helpers.

Engine, stage, guard, and pivot modules are deliberately not imported here so
this package stays GPU-free. Helper modules resolve on first attribute access.
"""
from __future__ import annotations

from importlib import import_module
from typing import Any

_CONFIG = frozenset({
    "app_support_dir",
    "decision_log_path",
    "engine_name",
    "model_dir",
    "ttl_seconds",
})
_LOG = frozenset({
    "append_decision",
    "read_decisions",
})

__all__ = sorted(_CONFIG | _LOG)


def __getattr__(name: str) -> Any:
    if name in _CONFIG:
        return getattr(import_module(".config", __name__), name)
    if name in _LOG:
        return getattr(import_module(".decision_log", __name__), name)
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
