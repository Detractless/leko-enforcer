"""Choose the live STT backend and its existing lazy lifecycle."""
import os
from pathlib import Path

from .kroko_recognizer import KrokoRecognizer
from .stt_lifecycle import SttLifecycle


DEFAULT_MODEL_DIR = Path.home() / "Library/Application Support/Leko/models/kroko-asr-xl-en-offline"


def create_stt_lifecycle(phonon_path, phonon_loader, environ=None):
    env = os.environ if environ is None else environ
    backend = env.get("LEKO_STT_BACKEND", "kroko").strip().lower()
    if backend == "kroko":
        model_path = Path(env.get("LEKO_KROKO_MODEL_DIR", str(DEFAULT_MODEL_DIR))).expanduser()
        return backend, SttLifecycle(model_path, KrokoRecognizer, idle_timeout_s=300.0)
    if backend == "phonon":
        return backend, SttLifecycle(phonon_path, phonon_loader, idle_timeout_s=300.0)
    raise ValueError(f"Unsupported LEKO_STT_BACKEND: {backend!r}; choose kroko or phonon")
