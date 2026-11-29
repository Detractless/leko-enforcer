"""Ensure unvalidated recognition is never selected implicitly."""
import os
import types
import unittest
from unittest.mock import Mock, patch

from voice.stt.dictation.integration import install_background_capture


class RolloutTests(unittest.TestCase):
    def test_segmented_mode_is_disabled_without_approved_gates(self):
        detector = object()
        manager = types.SimpleNamespace(detector=detector, sample_rate=16000)
        with patch.dict(os.environ, {}, clear=True):
            self.assertFalse(install_background_capture(manager, 'kroko', Mock(), Mock(), Mock()))
        self.assertIs(manager.detector, detector)
