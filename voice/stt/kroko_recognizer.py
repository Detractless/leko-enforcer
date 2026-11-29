"""Offline Kroko transcription through sherpa-onnx."""
from pathlib import Path

import numpy as np


class KrokoRecognizer:
    """Load one model and create an isolated decoding stream per utterance."""

    def __init__(self, model_dir: Path, *, threads=4, beam=2):
        model_dir = Path(model_dir).expanduser()
        paths = {name: model_dir / name for name in (
            "encoder.onnx", "decoder.onnx", "joiner.onnx", "tokens.txt"
        )}
        missing = [str(path) for path in paths.values() if not path.is_file()]
        if missing:
            raise FileNotFoundError("Kroko model files missing: " + ", ".join(missing))
        try:
            import sherpa_onnx
        except ImportError as exc:
            raise RuntimeError("Kroko requires sherpa-onnx in the active Python environment") from exc
        self._recognizer = sherpa_onnx.OfflineRecognizer.from_transducer(
            encoder=str(paths["encoder.onnx"]), decoder=str(paths["decoder.onnx"]),
            joiner=str(paths["joiner.onnx"]), tokens=str(paths["tokens.txt"]),
            decoding_method="modified_beam_search", max_active_paths=beam, num_threads=threads,
        )

    def generate(self, audio):
        samples = np.ascontiguousarray(audio, dtype=np.float32).reshape(-1)
        if not samples.size:
            return ""
        stream = self._recognizer.create_stream()
        stream.accept_waveform(16000, samples)
        self._recognizer.decode_stream(stream)
        return stream.result.text
