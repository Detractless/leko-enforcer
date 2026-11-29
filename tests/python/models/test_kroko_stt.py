"""Backend selection, Kroko decoding, and transcript normalization."""
import ast
from pathlib import Path
import sys
import tempfile
import threading
import types
import unittest
from unittest.mock import Mock, patch

import numpy as np

from voice.stt.kroko_recognizer import KrokoRecognizer
from voice.stt.spoken_to_written import normalize_written_text
from voice.stt.stt_backend import create_stt_lifecycle


class KrokoSttTests(unittest.TestCase):
    def test_default_and_configured_model_directory(self):
        backend, lifecycle = create_stt_lifecycle(Path('/phonon'), Mock(), {})
        self.assertEqual(backend, 'kroko')
        self.assertEqual(lifecycle.model_path.name, 'kroko-asr-xl-en-offline')
        backend, lifecycle = create_stt_lifecycle(Path('/phonon'), Mock(), {'LEKO_KROKO_MODEL_DIR': '/custom/model'})
        self.assertEqual((backend, lifecycle.model_path), ('kroko', Path('/custom/model')))

    def test_phonon_fallback_and_invalid_selection(self):
        loader = Mock(return_value=object())
        backend, lifecycle = create_stt_lifecycle(Path('/phonon'), loader, {'LEKO_STT_BACKEND': 'phonon'})
        self.assertEqual(backend, 'phonon')
        lifecycle.get_model()
        loader.assert_called_once_with(Path('/phonon'))
        with self.assertRaisesRegex(ValueError, 'Unsupported LEKO_STT_BACKEND'):
            create_stt_lifecycle(Path('/phonon'), loader, {'LEKO_STT_BACKEND': 'other'})

    def test_missing_model_reports_files(self):
        with tempfile.TemporaryDirectory() as directory:
            with self.assertRaisesRegex(FileNotFoundError, 'encoder.onnx'):
                KrokoRecognizer(Path(directory))

    def test_kroko_decodes_then_normalizes_in_live_transcription(self):
        stream = Mock()
        stream.result.text = 'block reddit.com for thirty minutes'
        recognizer = Mock()
        recognizer.create_stream.return_value = stream
        sherpa = types.SimpleNamespace(OfflineRecognizer=Mock())
        sherpa.OfflineRecognizer.from_transducer.return_value = recognizer
        with tempfile.TemporaryDirectory() as directory:
            for name in ('encoder.onnx', 'decoder.onnx', 'joiner.onnx', 'tokens.txt'):
                (Path(directory) / name).touch()
            with patch.dict(sys.modules, {'sherpa_onnx': sherpa}):
                model = KrokoRecognizer(Path(directory))
        source = Path(__file__).resolve().parents[3] / 'voice/core/assistant.py'
        tree = ast.parse(source.read_text())
        function = next(node for node in tree.body if isinstance(node, ast.FunctionDef) and node.name == 'transcribe_audio')
        namespace = {'np': np, 'mx': Mock(), 'TRANSCRIPTION_LOCK': threading.RLock(), 'prepare_audio_for_stt': lambda audio: audio,
                     'get_stt': lambda: model, '_stt_backend': 'kroko',
                     'normalize_written_text': normalize_written_text}
        exec(compile(ast.Module(body=[function], type_ignores=[]), str(source), 'exec'), namespace)
        audio = np.array([0.2, -0.1], dtype=np.float32)
        self.assertEqual(namespace['transcribe_audio'](audio), 'Block reddit.com for 30 minutes')
        stream.accept_waveform.assert_called_once()
        self.assertEqual(stream.accept_waveform.call_args.args[0], 16000)
        np.testing.assert_array_equal(stream.accept_waveform.call_args.args[1], audio)
        recognizer.decode_stream.assert_called_once_with(stream)


if __name__ == '__main__':
    unittest.main()
