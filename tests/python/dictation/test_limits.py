"""Exercise capture adaptation without a microphone."""
import threading
import types
import unittest
from unittest.mock import Mock

import numpy as np

from voice.audio_io.push_to_talk.push_to_talk import PushToTalkDetector
from voice.stt.dictation.capture_adapter import CaptureAdapter
from voice.stt.dictation.integration import confirm_limited_turn
from voice.stt.dictation.runtime_bridge import handle_captured_speech


class CaptureAdapterTests(unittest.TestCase):
    def test_ten_minute_limit_notifies_and_preserves_audio(self):
        complete = threading.Event()
        captured = []
        detector = PushToTalkDetector(grace_s=0.01)
        detector.on_expired = lambda audio: (captured.append(audio), complete.set())
        worker = Mock()
        adapter = CaptureAdapter(detector, lambda: worker, sample_rate=1)
        notice = threading.Event()
        adapter.on_limit = notice.set
        self.assertTrue(adapter.begin_hold())
        adapter.feed(np.arange(605, dtype=np.int16))
        self.assertTrue(notice.wait(2))
        self.assertTrue(complete.wait(2))
        self.assertEqual(len(captured[0]), 600)
        self.assertEqual(adapter.take(captured[0]), (worker, True))
        self.assertEqual(len(worker.feed.call_args.args[0]), 600)

    def test_limit_transcript_requires_confirmation_before_action(self):
        controller = type('Controller', (), {})()
        controller.bridge = Mock()
        confirm = lambda text: True if text == 'confirm' else False
        self.assertEqual(confirm_limited_turn(controller, 'block example', True, confirm), (None, False))
        self.assertEqual(confirm_limited_turn(controller, 'confirm', False, confirm), ('block example', True))
        self.assertEqual(confirm_limited_turn(controller, 'block example', True, confirm), (None, False))
        self.assertEqual(confirm_limited_turn(controller, 'cancel', False, confirm), (None, False))
        self.assertIsNone(controller._limited_query)

    def test_capped_turn_routes_only_after_voice_confirmation(self):
        audio = np.ones(10, dtype=np.float32)
        worker = Mock()
        worker.finish.return_value = 'block example'
        adapter = CaptureAdapter(PushToTalkDetector(), Mock())
        adapter._completed[id(audio)] = (audio, worker, True)
        serialized = Mock()
        serialized.is_superseded.return_value = False
        controller = types.SimpleNamespace(
            turn_manager=types.SimpleNamespace(detector=adapter, take_turn_diagnostics=lambda _: {}),
            bridge=Mock(), session_log=Mock(), worker=serialized,
            conversation=types.SimpleNamespace(pending=None, mark_thinking=Mock()),
            args=types.SimpleNamespace(ui=True, settings=None), _capture_turn_id='one',
            submit_response=lambda fn, token: fn(1))
        voice = types.SimpleNamespace(transcribe_audio=Mock(return_value='yes'),
                                      normalize_written_text=lambda value: value, process_query=Mock())
        record = Mock()
        confirmation = lambda value: True if value == 'yes' else None
        handle_captured_speech(controller, audio, 'token', voice, record, confirmation, lambda _: False)
        voice.process_query.assert_not_called()
        handle_captured_speech(controller, np.ones(2), 'token', voice, record, confirmation, lambda _: False)
        self.assertEqual(voice.process_query.call_args.args[0], 'block example')
        record.assert_not_called()

    def test_cancel_discards_worker(self):
        detector = PushToTalkDetector(grace_s=0.01)
        worker = Mock()
        adapter = CaptureAdapter(detector, lambda: worker, sample_rate=10, limit_seconds=2)
        adapter.begin_hold()
        adapter.feed(np.zeros(5, dtype=np.int16))
        adapter.cancel()
        worker.cancel.assert_called_once()
        self.assertEqual(adapter.mode, 'idle')

    def test_limit_cannot_be_extended_by_reholding(self):
        detector = PushToTalkDetector(grace_s=1)
        adapter = CaptureAdapter(detector, Mock(side_effect=Mock), sample_rate=1, limit_seconds=2)
        adapter.begin_hold()
        adapter.feed(np.zeros(2, dtype=np.int16))
        self.assertFalse(adapter.begin_hold())
        adapter.cancel()

    def test_rehold_in_grace_keeps_same_worker(self):
        detector = PushToTalkDetector(grace_s=2.0)
        factory = Mock(side_effect=lambda: Mock())
        adapter = CaptureAdapter(detector, factory, sample_rate=10, limit_seconds=20)
        adapter.begin_hold()
        adapter.feed(np.zeros(4, dtype=np.int16))
        adapter.release_hold()
        adapter.begin_hold()
        adapter.feed(np.zeros(4, dtype=np.int16))
        self.assertEqual(factory.call_count, 1)
        adapter.cancel()


if __name__ == '__main__':
    unittest.main()
