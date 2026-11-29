"""Ensure failures cannot send partial transcripts to the router."""
import unittest
import threading
from unittest.mock import Mock

import numpy as np

from voice.stt.dictation.integration import finish_background
from voice.stt.dictation.background_dictation import BackgroundDictation


class FallbackTests(unittest.TestCase):
    def test_full_queue_marks_turn_for_full_recording_fallback(self):
        entered, release = threading.Event(), threading.Event()
        def decode(_audio):
            entered.set()
            release.wait(2)
            return 'partial'
        worker = BackgroundDictation(decode, sample_rate=1000, window_s=1, queue_frames=1)
        self.assertTrue(worker.feed(np.zeros(1500, dtype=np.int16)))
        self.assertTrue(entered.wait(2))
        self.assertTrue(worker.feed(np.zeros(100, dtype=np.int16)))
        self.assertFalse(worker.feed(np.zeros(100, dtype=np.int16)))
        release.set()
        self.assertIsNone(worker.finish(1700))

    def test_failures_use_complete_recording_or_report_error(self):
        audio = np.arange(100, dtype=np.float32)
        worker = Mock()
        normalize = Mock()
        fallback = Mock(return_value='complete')
        for failure in (None, '', RuntimeError('worker failed')):
            worker.finish.side_effect = failure if isinstance(failure, Exception) else None
            worker.finish.return_value = failure
            self.assertEqual(finish_background(audio, (worker, False), fallback, normalize), ('complete', False))
            self.assertIs(fallback.call_args.args[0], audio)
        normalize.assert_not_called()
        fallback.side_effect = RuntimeError('fallback failed')
        worker.finish.side_effect = None
        worker.finish.return_value = None
        with self.assertRaisesRegex(RuntimeError, 'fallback failed'):
            finish_background(audio, (worker, False), fallback, normalize)
