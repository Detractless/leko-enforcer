"""Plug-in DecisionEngine interface with deterministic and stock GLiDE implementations."""

from __future__ import annotations

import sys
import time
from pathlib import Path
from typing import Any, Mapping, Protocol, runtime_checkable

from . import config


@runtime_checkable
class DecisionEngine(Protocol):
    name: str

    def decide(self, question: str, options: Mapping[str, str], state: str = "") -> dict:
        ...


def choice(
    label: str,
    probabilities: Mapping[str, float],
    margin: float = 1.0,
    latency_ms: float = 0.0,
    calls: int = 1,
    path: str = "",
) -> dict:
    probs = {str(key): float(value) for key, value in probabilities.items()}
    return {
        "predicted": label,
        "probabilities": probs,
        "margin": float(margin),
        "latency_ms": float(latency_ms),
        "calls": calls,
        "path": path,
        "raw_predictions": [label],
    }


class DeterministicDecisionEngine:
    """GPU-free, network-free engine used as the default and as a fallback."""

    name = "deterministic"

    def __init__(self, reason: str = "") -> None:
        self.reason = reason

    def decide(self, question: str, options: Mapping[str, str], state: str = "") -> dict:
        labels = list(options)
        label = labels[0] if labels else "none_of_these"
        return choice(label, {key: 1.0 if key == label else 0.0 for key in labels}, path="deterministic")

    def close(self) -> None:
        return None


class GlideDecisionEngine:
    """Loads unmodified stock GLiDE-0.4B from a local path or the local Hugging Face cache."""

    name = "glide"

    def __init__(
        self,
        model_dir: str | Path | None = None,
        device: str | None = None,
        model: Any = None,
    ) -> None:
        self.requested_dir = Path(model_dir) if model_dir else config.model_dir()
        self.device = device or ""
        self._model = model
        self._loaded = model is not None

    def _resolve_path(self) -> str:
        if self.requested_dir is not None:
            if not self.requested_dir.exists():
                raise FileNotFoundError(f"GLiDE model directory is missing: {self.requested_dir}")
            return str(self.requested_dir)
        cache = Path.home() / ".cache" / "huggingface" / "hub" / "models--fastino--GLiDE-0.4B"
        if not cache.exists():
            raise FileNotFoundError("GLiDE model is not in the local Hugging Face cache")
        return "fastino/GLiDE-0.4B"

    def _import_root(self) -> Path:
        if self.requested_dir is not None:
            return self.requested_dir
        cache = Path.home() / ".cache" / "huggingface" / "hub" / "models--fastino--GLiDE-0.4B"
        snapshots = sorted((cache / "snapshots").iterdir()) if (cache / "snapshots").exists() else []
        return snapshots[-1] if snapshots else cache

    def _load(self) -> None:
        import torch

        root = self._import_root()
        if str(root) not in sys.path:
            sys.path.insert(0, str(root))
        from glide import Glide

        device = self.device or ("mps" if torch.backends.mps.is_available() else "cpu")
        self._model = Glide.from_pretrained(
            self._resolve_path(), device=device, dtype=torch.bfloat16, vision=False
        )
        self.device = self._model.device
        self._loaded = True

    def _sync(self) -> None:
        if self.device == "mps":
            import torch

            torch.mps.synchronize()

    def decide(self, question: str, options: Mapping[str, str], state: str = "") -> dict:
        if not self._loaded:
            self._load()
        request = {
            "state": state,
            "questions": {
                "decision": {
                    "type": "choice",
                    "instructions": question,
                    "criteria": dict(options),
                }
            },
        }
        self._sync()
        started = time.perf_counter()
        result = self._model.decide(**request)
        self._sync()
        elapsed = (time.perf_counter() - started) * 1000.0
        answer = result["answers"]["decision"]
        return choice(
            answer["choice"],
            answer["probabilities"],
            float(answer["confidence"]),
            elapsed,
            path="glide",
        )

    def close(self) -> None:
        self._model = None
        self._loaded = False


def get_engine(engine: DecisionEngine | None = None) -> DecisionEngine:
    """Return an injected engine, or build one from config with a safe offline fallback."""
    if engine is not None:
        return engine
    if config.engine_name() == "deterministic":
        return DeterministicDecisionEngine()
    try:
        return GlideDecisionEngine()
    except Exception as exc:
        return DeterministicDecisionEngine(reason=f"glide unavailable: {exc}")


def make_decider(engine: DecisionEngine):
    """Adapt any DecisionEngine to the decide(question, options, state) callable used by stages."""

    def decide(question: str, options: Mapping[str, str], state: str = "") -> dict:
        result = engine.decide(question, options, state)
        if not isinstance(result, dict) or "predicted" not in result:
            result = choice(str(result), options)
        result.setdefault("probabilities", {})
        result.setdefault("margin", 1.0)
        result.setdefault("latency_ms", 0.0)
        result.setdefault("calls", 1)
        result.setdefault("path", getattr(engine, "name", "engine"))
        result.setdefault("raw_predictions", [result["predicted"]])
        return result

    return decide
