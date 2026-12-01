"""On-demand Parakeet second-pass transcription with no startup model load."""
from __future__ import annotations

import logging
import os
import platform
import re
import threading
from pathlib import Path
from typing import Any, Callable, Mapping

from .spoken_to_written import normalize_written_text
from .stt_lifecycle import SttLifecycle

LOGGER = logging.getLogger(__name__)
MODEL_REPOSITORY = "csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8"
DEFAULT_IDLE_TIMEOUT_S = 300.0
_lifecycle: SttLifecycle | None = None
_decode_lock = threading.Lock()


def default_model_dir(environ: Mapping[str, str] | None = None) -> Path:
    """Return a per-user support path without creating or downloading model files."""
    env = os.environ if environ is None else environ
    configured = env.get("LEKO_PARAKEET_MODEL_DIR", "").strip()
    if configured:
        return Path(configured).expanduser()
    system = platform.system()
    if system == "Windows":
        root = Path(env.get("LOCALAPPDATA", str(Path.home() / "AppData/Local")))
    elif system == "Darwin":
        root = Path.home() / "Library/Application Support"
    else:
        root = Path(env.get("XDG_DATA_HOME", str(Path.home() / ".local/share")))
    return root / "Leko" / "models" / "parakeet-tdt-0.6b-v2-int8"


class ParakeetRecognizer:
    """Small adapter over sherpa-onnx's offline NeMo transducer."""

    def __init__(self, model_dir: Path, *, threads: int = 4):
        model_dir = Path(model_dir).expanduser()
        names = ("encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt")
        paths = {name: model_dir / name for name in names}
        missing = [str(path) for path in paths.values() if not path.is_file()]
        if missing:
            raise FileNotFoundError("Parakeet model files missing: " + ", ".join(missing))
        try:
            import sherpa_onnx
        except ImportError as exc:
            raise RuntimeError("Parakeet fallback requires sherpa-onnx") from exc
        self._recognizer = sherpa_onnx.OfflineRecognizer.from_transducer(
            encoder=str(paths["encoder.int8.onnx"]),
            decoder=str(paths["decoder.int8.onnx"]),
            joiner=str(paths["joiner.int8.onnx"]),
            tokens=str(paths["tokens.txt"]),
            model_type="nemo_transducer",
            decoding_method="greedy_search",
            num_threads=threads,
            provider="cpu",
        )

    def generate(self, audio: Any) -> str:
        """Decode one complete 16 kHz mono float audio buffer."""
        import numpy as np

        samples = np.ascontiguousarray(audio, dtype=np.float32).reshape(-1)
        if not samples.size:
            return ""
        stream = self._recognizer.create_stream()
        stream.accept_waveform(16000, samples)
        self._recognizer.decode_stream(stream)
        return stream.result.text


def create_lifecycle(environ: Mapping[str, str] | None = None) -> SttLifecycle:
    """Create an unloaded lifecycle; model weights are neither installed nor fetched."""
    return SttLifecycle(
        default_model_dir(environ),
        ParakeetRecognizer,
        idle_timeout_s=DEFAULT_IDLE_TIMEOUT_S,
    )


def _get_lifecycle() -> SttLifecycle:
    global _lifecycle
    if _lifecycle is None:
        _lifecycle = create_lifecycle()
    return _lifecycle


def unload_parakeet() -> None:
    """Release a previously requested fallback model from process memory."""
    with _decode_lock:
        if _lifecycle is not None:
            _lifecycle.unload()


def transcript_looks_glitched(text: str) -> bool:
    """Detect only empty, non-word, or obviously repeated garbled transcripts."""
    words = re.findall(r"[A-Za-z]+(?:'[A-Za-z]+)?", text)
    if not words:
        return True
    if len(words) >= 6 and len(set(word.casefold() for word in words)) == 1:
        return True
    printable = sum(char.isalnum() or char.isspace() or char in ".,!?'-" for char in text)
    return bool(text) and printable / len(text) < 0.65


def maybe_retry_with_parakeet(
    audio: Any,
    primary_text: str,
    *,
    force: bool = False,
    auto_retry: bool | None = None,
    fallback: Callable[[Any], str] | None = None,
    normalize: Callable[[str], str] = normalize_written_text,
) -> str:
    """Keep Kroko unless explicitly retried or opt-in glitch retry is enabled.

    Set LEKO_PARAKEET_AUTO_RETRY=1 to retry empty or obviously garbled transcripts.
    """
    enabled = os.environ.get("LEKO_PARAKEET_AUTO_RETRY", "").strip().lower() in {"1", "true", "yes"}
    if auto_retry is not None:
        enabled = auto_retry
    if not force and not (enabled and transcript_looks_glitched(primary_text)):
        return primary_text
    transcribe = fallback if fallback is not None else retry_with_parakeet
    try:
        result = normalize(transcribe(audio).strip())
    except Exception:
        LOGGER.exception("Parakeet second-pass transcription failed; keeping the Kroko transcript")
        return primary_text
    return result or primary_text


def retry_with_parakeet(
    audio: Any,
    *,
    environ: Mapping[str, str] | None = None,
) -> str:
    """Run on in-memory audio; unload after retry unless keep-loaded is configured."""
    env = os.environ if environ is None else environ
    keep_loaded = env.get("LEKO_PARAKEET_KEEP_LOADED", "").strip().lower() in {"1", "true", "yes"}
    with _decode_lock:
        lifecycle = _get_lifecycle() if environ is None else create_lifecycle(environ)
        lifecycle.set_transcribing(True)
        try:
            model = lifecycle.get_model()
            return normalize_written_text(model.generate(audio))
        finally:
            lifecycle.set_transcribing(False)
            if not keep_loaded:
                lifecycle.unload()


__all__ = [
    "MODEL_REPOSITORY",
    "ParakeetRecognizer",
    "create_lifecycle",
    "default_model_dir",
    "maybe_retry_with_parakeet",
    "retry_with_parakeet",
    "transcript_looks_glitched",
    "unload_parakeet",
]
