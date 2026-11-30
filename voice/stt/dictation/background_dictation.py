"""Bounded, ordered background decoding for one push-to-talk recording."""
from __future__ import annotations

import queue
import threading
from typing import Callable, Optional

import numpy as np


MIN_BACKGROUND_S = 15.0
MIN_PAUSE_S = 0.25
QUIET_RMS = 0.01


def quiet_split(samples: np.ndarray, target: int, sample_rate: int,
                min_pause_s: float = 0.03) -> Optional[int]:
    """Choose the quietest pause around the target, retaining all samples."""
    radius = min(target // 3, sample_rate * 3)
    window = max(1, int(sample_rate * min_pause_s))
    begin = max(window, target - radius)
    end = min(len(samples) - window, target + radius)
    if end <= begin:
        return None
    candidates = range(begin, end + 1, max(1, window // 4))
    split = min(candidates, key=lambda i: float(np.mean(np.square(samples[i:i + window]))))
    rms = float(np.sqrt(np.mean(np.square(samples[split:split + window]))))
    return split + window // 2 if rms <= QUIET_RMS else None


class BackgroundDictation:
    """Feed short frames without waiting for decoding; finalize or request fallback."""

    def __init__(self, transcribe: Callable[[np.ndarray], str], sample_rate: int = 16000,
                 window_s: float = 10.0, queue_frames: int = 128, min_s: float = 0.0,
                 min_pause_s: float = 0.03):
        self._transcribe = transcribe
        self._sample_rate = sample_rate
        self._target = max(1, int(window_s * sample_rate))
        self._needed = max(self._target + 1, int(self._target * 1.35))
        self._min_samples = int(min_s * sample_rate)
        self._min_pause_s = min_pause_s
        self._queue: queue.Queue = queue.Queue(maxsize=queue_frames)
        self._producer_lock = threading.Lock()
        self._closed = threading.Event()
        self._cancelled = threading.Event()
        self._failed = threading.Event()
        self._fed = 0
        self._processed = 0
        self._results: list[str] = []
        # Only segment boundaries are queued. The text stays in the ordered results.
        self._boundaries = queue.SimpleQueue()
        self._thread = threading.Thread(target=self._run, daemon=True)
        self._thread.start()

    def feed(self, frame) -> bool:
        if not self._producer_lock.acquire(blocking=False):
            self._failed.set()
            return False
        try:
            if self._closed.is_set() or self._cancelled.is_set() or self._failed.is_set():
                return False
            samples = np.asarray(frame, dtype=np.int16).reshape(-1).copy()
            try:
                self._queue.put_nowait(samples)
            except queue.Full:
                self._failed.set()
                return False
            self._fed += len(samples)
            return True
        finally:
            self._producer_lock.release()

    def cancel(self) -> None:
        self._cancelled.set()
        self._closed.set()

    def close(self) -> None:
        with self._producer_lock:
            self._closed.set()

    def finish(self, expected_samples: int, on_partial=None) -> Optional[str]:
        if expected_samples < self._min_samples:
            self.cancel()
            self._thread.join(timeout=1)
            return None
        self.close()
        if on_partial and self._fed == expected_samples:
            while self._thread.is_alive():
                count = self._boundaries.get()
                if count is None or self._failed.is_set() or self._cancelled.is_set():
                    break
                on_partial(" ".join(self._results[:count]))
        self._thread.join()
        if self._failed.is_set() or self._cancelled.is_set():
            return None
        if self._fed != expected_samples or self._processed != expected_samples:
            return None
        return " ".join(text for text in self._results if text).strip()

    def _decode(self, samples: np.ndarray) -> None:
        if not len(samples) or self._cancelled.is_set():
            return
        text = self._transcribe(samples.astype(np.float32) / 32768.0)
        if text is None or not text.strip():
            raise ValueError("Segment was not accepted for transcription")
        self._results.append(text.strip())
        self._processed += len(samples)

    def _run(self) -> None:
        pending = np.empty(0, dtype=np.int16)
        try:
            while not self._cancelled.is_set() and not self._failed.is_set():
                try:
                    frame = self._queue.get(timeout=0.05)
                except queue.Empty:
                    if self._closed.is_set():
                        break
                    continue
                pending = np.concatenate((pending, frame))
                while len(pending) >= self._needed and not self._cancelled.is_set():
                    split = quiet_split(pending.astype(np.float32) / 32768.0, self._target,
                                        self._sample_rate, self._min_pause_s)
                    if split is None:
                        if len(pending) >= self._target * 2:
                            self._failed.set()
                        break
                    self._decode(pending[:split])
                    self._boundaries.put(len(self._results))
                    pending = pending[split:]
            if not self._cancelled.is_set() and not self._failed.is_set():
                self._decode(pending)
        except Exception:
            self._failed.set()
        finally:
            self._boundaries.put(None)
