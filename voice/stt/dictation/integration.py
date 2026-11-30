"""Opt-in wiring for background capture and final transcript assembly."""
from __future__ import annotations

import os
import threading
import time

from .background_dictation import MIN_BACKGROUND_S, MIN_PAUSE_S, BackgroundDictation
from .capture_adapter import CaptureAdapter


TRANSCRIPTION_LOCK = threading.RLock()


def install_background_capture(manager, backend, get_model, lifecycle, prepare):
    """Use the original detector unless an explicit Kroko evaluation is requested."""
    if os.environ.get('LEKO_BACKGROUND_DICTATION') != '1' or backend != 'kroko':
        return False

    def transcribe_segment(audio):
        with TRANSCRIPTION_LOCK:
            prepared = prepare(audio)
            if prepared is None:
                return None
            lifecycle.set_transcribing(True)
            try:
                result = get_model().generate(prepared)
                return getattr(result, 'text', str(result)).strip()
            finally:
                lifecycle.set_transcribing(False)

    manager.detector = CaptureAdapter(
        manager.detector,
        lambda: BackgroundDictation(transcribe_segment, sample_rate=manager.sample_rate,
                                    min_s=MIN_BACKGROUND_S, min_pause_s=MIN_PAUSE_S),
        sample_rate=manager.sample_rate,
    )
    return True


def finish_background(audio, background, fallback, normalize, on_partial=None):
    """Finish one worker; on any mismatch use the complete original recording."""
    if background is None:
        return fallback(audio), False
    worker, limited = background
    try:
        raw = worker.finish(len(audio), on_partial=on_partial) if on_partial else worker.finish(len(audio))
    except Exception:
        worker.cancel()
        raw = None
    if raw is None or not raw.strip():
        return fallback(audio), limited
    return normalize(raw), limited


def confirm_limited_turn(controller, text, limited, confirmation):
    """Require an explicit response before routing a limit-truncated command."""
    if limited:
        controller._limited_query = (text, time.monotonic() + 120.0) if text else None
        controller.bridge.emit_reply_card(
            'Recording reached the 10-minute limit. Say confirm to submit the captured text, '
            'or cancel to discard it. ' + text
        )
        return None, False
    pending = getattr(controller, '_limited_query', None)
    if pending is None:
        return text, False
    controller._limited_query = None
    if time.monotonic() < pending[1] and confirmation(text) is True:
        return pending[0], True
    controller.bridge.emit_reply_card('The limited recording was not submitted. Please repeat your request.')
    return None, False
