"""Test helpers for the GLiDE router: scripted engines with no model or network."""

import atexit
import os
import shutil
import tempfile
from pathlib import Path

_TEMP_LOG_DIR = tempfile.mkdtemp(prefix="leko-glide-router-tests-")
_PREVIOUS_LOG_PATH = os.environ.get("LEKO_DECISION_LOG_PATH")
os.environ["LEKO_DECISION_LOG_PATH"] = str(Path(_TEMP_LOG_DIR) / "decision_log.jsonl")


@atexit.register
def _restore_log_path() -> None:
    if _PREVIOUS_LOG_PATH is None:
        os.environ.pop("LEKO_DECISION_LOG_PATH", None)
    else:
        os.environ["LEKO_DECISION_LOG_PATH"] = _PREVIOUS_LOG_PATH
    shutil.rmtree(_TEMP_LOG_DIR, ignore_errors=True)


def _response(label, probabilities=None, margin=0.9):
    probs = probabilities or {label: 0.9}
    return {
        "predicted": label,
        "probabilities": probs,
        "margin": margin,
        "latency_ms": 0.0,
        "calls": 1,
        "path": "mock",
        "raw_predictions": [label],
    }


resp = _response


def scripted(mapping=None, sequence=None):
    """Build a fake engine. mapping keys match a question substring or an option label."""
    mapping = dict(mapping or {})
    pending = list(sequence or [])

    class Engine:
        name = "mock"

        def __init__(self):
            self.calls = []

        def decide(self, question, options, state=""):
            self.calls.append(question)
            item = pending.pop(0) if pending else None
            if item is None:
                for key, value in mapping.items():
                    if key in question or key in options:
                        item = value
                        break
            if item is None:
                label = list(options)[0]
                probs = {key: 0.9 if key == label else 0.05 for key in options}
                item = _response(label, probs)
            if callable(item):
                item = item(options)
            result = dict(item)
            result.setdefault("probabilities", {})
            result.setdefault("margin", 0.9)
            result.setdefault("latency_ms", 0.0)
            result.setdefault("calls", 1)
            result.setdefault("path", "mock")
            result.setdefault("raw_predictions", [result["predicted"]])
            return result

    return Engine()
