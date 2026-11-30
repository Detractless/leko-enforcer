"""Exercise background decoding without a microphone or model."""
import threading
import types
import unittest
from unittest.mock import Mock

import numpy as np

from voice.stt.dictation.background_dictation import BackgroundDictation, quiet_split
from voice.stt.dictation.capture_adapter import CaptureAdapter
from voice.stt.dictation import integration
from voice.stt.dictation.integration import finish_background, install_background_capture
from voice.stt.dictation.runtime_bridge import handle_captured_speech
from voice.audio_io.push_to_talk.push_to_talk import PushToTalkDetector


class BackgroundWorkerTests(unittest.TestCase):
    def test_released_turn_previews_prefix_while_final_segment_is_blocked(self):
        entered_tail, release_tail, preview_seen = (threading.Event() for _ in range(3))
        prefix = 'A long recorded question. ' * 6
        parts = iter([prefix.strip(), 'The last words.'])

        def decode(_audio):
            part = next(parts)
            if part == 'The last words.':
                entered_tail.set()
                self.assertTrue(release_tail.wait(3))
            return part

        worker = BackgroundDictation(decode, sample_rate=1000, window_s=1)
        audio = np.zeros(1500, dtype=np.int16)
        worker.feed(audio)
        worker.close()
        self.assertTrue(entered_tail.wait(2))
        detector = CaptureAdapter(PushToTalkDetector(), lambda: worker)
        detector._completed[id(audio)] = (audio, worker, False)
        bridge, voice, conversation = Mock(), Mock(), Mock()
        bridge.emit.side_effect = lambda event: preview_seen.set()
        voice.normalize_written_text.side_effect = lambda value: value
        controller = types.SimpleNamespace(
            turn_manager=types.SimpleNamespace(detector=detector, response_lock=threading.Lock()),
            worker=Mock(), bridge=bridge, session_log=Mock(), conversation=conversation,
            args=types.SimpleNamespace(ui=True, settings=None), _capture_turn_id='test',
            submit_response=lambda fn, _token: fn(1))
        controller.worker.is_superseded.return_value = False
        turn = threading.Thread(target=handle_captured_speech,
                                args=(controller, audio, 'token', voice, Mock(), lambda _: None, lambda _: False))
        turn.start()
        try:
            self.assertTrue(preview_seen.wait(2))
            self.assertEqual(bridge.emit.call_args.args[0]['query'], prefix.strip())
            conversation.mark_thinking.assert_not_called()
            voice.process_query.assert_not_called()
        finally:
            release_tail.set()
            turn.join(3)
        self.assertFalse(turn.is_alive())
        self.assertEqual(voice.process_query.call_args.args[0], prefix + 'The last words.')
        conversation.mark_thinking.assert_called_once_with(3.0)

    def test_decode_starts_during_nonblocking_capture(self):
        started = threading.Event()
        release = threading.Event()
        decoded = []
        def transcribe(samples):
            decoded.extend(samples.tolist())
            started.set()
            if not release.wait(2):
                raise TimeoutError('test decoder was not released')
            return 'part'
        worker = BackgroundDictation(transcribe, sample_rate=1000, window_s=1)
        audio = np.full(2000, 1000, dtype=np.int16)
        audio[900:1100] = 0
        frames = np.array_split(audio, 20)
        for frame in frames[:15]:
            self.assertTrue(worker.feed(frame))
        self.assertTrue(started.wait(2))
        for frame in frames[15:]:
            self.assertTrue(worker.feed(frame))
        release.set()
        self.assertEqual(worker.finish(len(audio)), 'part part')
        np.testing.assert_allclose(decoded, audio.astype(np.float32) / 32768.0)

    def test_no_quiet_boundary_falls_back(self):
        audio = np.full(2200, 10000, dtype=np.int16)
        self.assertIsNone(quiet_split(audio.astype(np.float32) / 32768, 1000, 1000))
        worker = BackgroundDictation(lambda _: 'unexpected', sample_rate=1000, window_s=1)
        self.assertTrue(worker.feed(audio))
        self.assertIsNone(worker.finish(len(audio)))

    def test_short_recording_uses_full_turn_fallback(self):
        worker = BackgroundDictation(lambda _: 'part', sample_rate=1000, window_s=1, min_s=3)
        self.assertTrue(worker.feed(np.zeros(2000, dtype=np.int16)))
        self.assertIsNone(worker.finish(2000))

    def test_pause_guard_rejects_short_dip_and_accepts_real_pause(self):
        samples = np.full(3000, 10000, dtype=np.int16)
        samples[1000:1100] = 0
        self.assertIsNone(quiet_split(samples.astype(np.float32) / 32768, 1000, 1000, min_pause_s=0.25))
        samples[1000:1300] = 0
        split = quiet_split(samples.astype(np.float32) / 32768, 1000, 1000, min_pause_s=0.25)
        self.assertIsNotNone(split)
        self.assertTrue(1000 <= split <= 1300)

    def test_failed_decode_and_sample_mismatch_fall_back(self):
        def fail(_samples):
            raise RuntimeError('decode failed')
        worker = BackgroundDictation(fail, sample_rate=1000, window_s=1)
        worker.feed(np.zeros(2000, dtype=np.int16))
        self.assertIsNone(worker.finish(2000))
        worker = BackgroundDictation(lambda _: 'part', sample_rate=1000, window_s=1)
        worker.feed(np.zeros(50, dtype=np.int16))
        self.assertIsNone(worker.finish(51))

    def test_cancel_discards_pending_result(self):
        entered, release = threading.Event(), threading.Event()
        def decode(_samples):
            entered.set()
            self.assertTrue(release.wait(2))
            return 'stale'
        worker = BackgroundDictation(decode, sample_rate=1000, window_s=1)
        worker.feed(np.zeros(1500, dtype=np.int16))
        self.assertTrue(entered.wait(2))
        worker.cancel()
        release.set()
        self.assertIsNone(worker.finish(1500))

    def test_release_rehold_routes_once_in_order(self):
        complete = threading.Event()
        detector = PushToTalkDetector(grace_s=0.15)
        bridge, log, worker = Mock(), Mock(), Mock()
        worker.is_superseded.return_value = False
        voice = types.SimpleNamespace(transcribe_audio=Mock(), normalize_written_text=lambda x: x,
                                      process_query=Mock())
        controller = types.SimpleNamespace(
            turn_manager=types.SimpleNamespace(detector=None, take_turn_diagnostics=lambda _: {}),
            bridge=bridge, session_log=log, worker=worker, conversation=Mock(),
            args=types.SimpleNamespace(ui=True, settings=None), _capture_turn_id='turn',
        )
        controller.submit_response = lambda fn, token: (fn(1), complete.set())
        detector.on_expired = lambda audio: handle_captured_speech(
            controller, audio, 'token', voice, lambda *_: None, lambda _: None, lambda _: False)
        parts = iter(['first', 'second', 'third'])
        adapter = CaptureAdapter(detector, lambda: BackgroundDictation(lambda _: next(parts),
                                 sample_rate=10, window_s=1), sample_rate=10, limit_seconds=60)
        controller.turn_manager.detector = adapter
        adapter.begin_hold(); adapter.feed(np.zeros(15, dtype=np.int16))
        adapter.release_hold(); adapter.begin_hold(); adapter.feed(np.zeros(5, dtype=np.int16))
        adapter.release_hold()
        self.assertTrue(complete.wait(3))
        voice.process_query.assert_called_once()
        self.assertEqual(voice.process_query.call_args.args[0], 'first second third')

    def test_normalization_occurs_after_segment_join(self):
        worker = Mock()
        worker.finish.return_value = 'thirty minutes'
        normalize, fallback = Mock(return_value='30 minutes'), Mock()
        text, limited = finish_background(np.zeros(5), (worker, False), fallback, normalize)
        self.assertEqual((text, limited), ('30 minutes', False))
        normalize.assert_called_once_with('thirty minutes')
        fallback.assert_not_called()

    def test_stale_generations_never_route(self):
        detector = PushToTalkDetector(grace_s=0)
        part = Mock()
        audio = np.zeros(10, dtype=np.float32)
        adapter = CaptureAdapter(detector, lambda: part)
        adapter._completed[id(audio)] = (audio, part, False)
        worker = Mock(); worker.is_superseded.return_value = True
        voice = types.SimpleNamespace(transcribe_audio=Mock(), normalize_written_text=lambda x: x,
                                      process_query=Mock())
        controller = types.SimpleNamespace(
            turn_manager=types.SimpleNamespace(detector=adapter, take_turn_diagnostics=lambda _: {}),
            bridge=Mock(), session_log=Mock(), worker=worker, args=types.SimpleNamespace(ui=True),
            _capture_turn_id='turn', submit_response=lambda fn, token: fn(1),
        )
        handle_captured_speech(controller, audio, 'token', voice, Mock(), lambda _: None, lambda _: False)
        part.cancel.assert_called_once()
        voice.process_query.assert_not_called()

    def test_superseded_during_decode_does_not_route(self):
        entered, release = threading.Event(), threading.Event()
        part = Mock()
        def finish(_size, on_partial=None):
            entered.set()
            release.wait(2)
            return 'stale command'
        part.finish.side_effect = finish
        audio = np.zeros(10, dtype=np.float32)
        adapter = CaptureAdapter(PushToTalkDetector(), lambda: part)
        adapter._completed[id(audio)] = (audio, part, False)
        superseded = threading.Event()
        worker = Mock()
        worker.is_superseded.side_effect = lambda _: superseded.is_set()
        voice = types.SimpleNamespace(transcribe_audio=Mock(), normalize_written_text=lambda x: x,
                                      process_query=Mock())
        threads = []
        def submit(fn, _token):
            thread = threading.Thread(target=fn, args=(1,))
            threads.append(thread)
            thread.start()
        controller = types.SimpleNamespace(
            turn_manager=types.SimpleNamespace(detector=adapter, take_turn_diagnostics=lambda _: {}),
            bridge=Mock(), session_log=Mock(), worker=worker, args=types.SimpleNamespace(ui=True),
            _capture_turn_id='turn', submit_response=submit)
        handle_captured_speech(controller, audio, 'token', voice, Mock(), lambda _: None, lambda _: False)
        self.assertTrue(entered.wait(2))
        superseded.set()
        release.set()
        threads[0].join(2)
        self.assertFalse(threads[0].is_alive())
        voice.process_query.assert_not_called()

    @unittest.mock.patch.object(integration, 'MIN_BACKGROUND_S', 0)
    def test_model_lifecycle_and_phonon_fallback(self, _patched=None):
        manager = types.SimpleNamespace(detector=PushToTalkDetector(), sample_rate=1000)
        lifecycle, prepare, model = Mock(), Mock(side_effect=lambda x: x), Mock()
        model.generate.return_value = 'words'
        with unittest.mock.patch.dict('os.environ', {'LEKO_BACKGROUND_DICTATION': '1'}):
            self.assertFalse(install_background_capture(manager, 'phonon', lambda: model, lifecycle, prepare))
            self.assertTrue(install_background_capture(manager, 'kroko', lambda: model, lifecycle, prepare))
            detector = manager.detector
            detector.begin_hold(); detector.feed(np.zeros(500, dtype=np.int16))
            worker = detector._worker
            self.assertEqual(worker.finish(500), 'words')
            self.assertEqual(lifecycle.set_transcribing.call_args_list,
                             [unittest.mock.call(True), unittest.mock.call(False)])
            detector.cancel()


if __name__ == '__main__':
    unittest.main()
