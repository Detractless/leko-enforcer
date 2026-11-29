"""Check segmented audio still passes through the existing speech filter."""
import os
import types
import unittest
from unittest.mock import Mock, patch

import numpy as np

from voice.audio_io.push_to_talk.push_to_talk import PushToTalkDetector
from voice.stt.dictation import integration
from voice.stt.dictation.integration import install_background_capture


class VoiceProtectionTests(unittest.TestCase):
    @patch.object(integration, 'MIN_BACKGROUND_S', 0)
    def test_segmented_capture_preserves_voice_protections(self, _patched=None):
        detector = PushToTalkDetector()
        manager = types.SimpleNamespace(detector=detector, sample_rate=1000)
        model, lifecycle = Mock(), Mock()
        model.generate.return_value = 'hello'
        prepare = Mock(side_effect=lambda audio: audio)
        with patch.dict(os.environ, {'LEKO_BACKGROUND_DICTATION': '1'}):
            self.assertTrue(install_background_capture(manager, 'kroko', lambda: model, lifecycle, prepare))
        manager.detector.begin_hold()
        manager.detector.feed(np.ones(500, dtype=np.int16))
        self.assertEqual(manager.detector._worker.finish(500), 'hello')
        prepare.assert_called_once()
        np.testing.assert_array_equal(model.generate.call_args.args[0], prepare.call_args.args[0])
        manager.detector.cancel()

        prepare.side_effect = lambda _: None
        manager.detector.begin_hold()
        manager.detector.feed(np.ones(500, dtype=np.int16))
        self.assertIsNone(manager.detector._worker.finish(500))
        model.generate.assert_called_once()
        manager.detector.cancel()
