"""Connect protected push-to-talk capture to one background worker per turn."""
from __future__ import annotations

import threading

import numpy as np


class CaptureAdapter:
    """Wrap a detector without modifying its capture or echo-cancellation code."""

    def __init__(self, detector, worker_factory, sample_rate=16000, limit_seconds=600):
        self._detector = detector
        self._worker_factory = worker_factory
        self._limit = int(sample_rate * limit_seconds)
        self._worker = None
        self._samples = 0
        self._limited = False
        self._signal = None
        self._signal_state = None
        self._completed = {}
        self.on_limit = None
        self._on_expired = detector.on_expired
        detector.on_expired = self._expired

    def __getattr__(self, name):
        return getattr(self._detector, name)

    def _start(self):
        self._worker = self._worker_factory()
        self._samples = 0
        self._limited = False
        signal = threading.Event()
        self._signal = signal
        state = {'limited': False, 'cancelled': False}
        self._signal_state = state
        worker = self._worker

        def watch_limit():
            signal.wait()
            if state['limited'] and not state['cancelled']:
                try:
                    if self.on_limit:
                        self.on_limit()
                finally:
                    if self._worker is worker:
                        self._detector.release_hold()

        threading.Thread(target=watch_limit, daemon=True).start()

    def begin_hold(self):
        if self._limited:
            return False
        if self._detector.mode == 'idle' and self._worker is None:
            self._start()
        started = self._detector.begin_hold()
        if started and self._worker is None:
            self._start()
        return started

    def feed(self, chunk_i16):
        if not self._detector.capture_enabled:
            return self._detector.feed(chunk_i16)
        samples = np.asarray(chunk_i16, dtype=np.int16).reshape(-1)
        remaining = max(0, self._limit - self._samples)
        accepted = samples[:remaining]
        result = self._detector.feed(accepted)
        if len(accepted):
            self._samples += len(accepted)
            if self._worker is not None:
                self._worker.feed(accepted)
        if self._samples >= self._limit and not self._limited:
            self._limited = True
            self._signal_state['limited'] = True
            self._signal.set()
        return result

    def _expired(self, audio):
        worker, limited = self._worker, self._limited
        self._worker = None
        self._limited = False
        if self._signal is not None:
            self._signal.set()
        if worker is not None:
            worker.close()
            self._completed[id(audio)] = (audio, worker, limited)
        if self._on_expired:
            try:
                self._on_expired(audio)
            except Exception:
                self._completed.pop(id(audio), None)
                if worker is not None:
                    worker.cancel()
                raise

    def take(self, audio):
        completed = self._completed.pop(id(audio), None)
        if completed is None or completed[0] is not audio:
            return None
        return completed[1], completed[2]

    def cancel(self):
        worker, self._worker = self._worker, None
        if self._signal is not None:
            self._signal_state['cancelled'] = True
            self._signal.set()
        if worker is not None:
            worker.cancel()
        self._detector.cancel()

    def reset(self):
        worker, self._worker = self._worker, None
        if self._signal is not None:
            self._signal_state['cancelled'] = True
            self._signal.set()
        if worker is not None:
            worker.cancel()
        self._detector.reset()
