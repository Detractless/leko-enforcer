"""Bounded, ordered background decoding for one push-to-talk recording."""
from __future__ import annotations

import queue
import threading
from typing import Callable, Optional

import numpy as np


def quiet_split(samples: np.ndarray, target: int, sample_rate: int) -> Optional[int]:
    """Choose the quietest 30 ms frame around the target, retaining all samples."""
    radius = min(target // 3, sample_rate * 3)
    frame = max(1, int(sample_rate * 0.03))
    begin = max(frame, target - radius)
    end = min(len(samples) - frame, target + radius)
    if end <= begin:
        return None
    candidates = range(begin, end + 1, frame)
    split = min(candidates, key=lambda i: float(np.mean(np.square(samples[i:i + frame]))))
    return split if float(np.sqrt(np.mean(np.square(samples[split:split + frame])))) <= 0.01 else None


class BackgroundDictation:
    """Feed short frames without waiting for decoding; finalize or request fallback."""

    def __init__(self, transcribe: Callable[[np.ndarray], str], sample_rate: int = 16000,
                 window_s: float = 10.0, queue_frames: int = 128):
        self._transcribe = transcribe
        self._sample_rate = sample_rate
        self._target = max(1, int(window_s * sample_rate))
        self._needed = max(self._target + 1, int(self._target * 1.35))
        self._queue: queue.Queue = queue.Queue(maxsize=queue_frames)
        self._producer_lock = threading.Lock()
        self._closed = threading.Event()
        self._cancelled = threading.Event()
        self._failed = threading.Event()
        self._fed = 0
        self._processed = 0
        self._results: list[str] = []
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

    def finish(self, expected_samples: int) -> Optional[str]:
        self.close()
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
                    split = quiet_split(pending.astype(np.float32) / 32768.0, self._target, self._sample_rate)
                    if split is None:
                        if len(pending) >= self._target * 2:
                            self._failed.set()
                        break
                    self._decode(pending[:split])
                    pending = pending[split:]
            if not self._cancelled.is_set() and not self._failed.is_set():
                self._decode(pending)
        except Exception:
            self._failed.set()
