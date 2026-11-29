"""Compare full-turn and background transcription on supplied WAV recordings."""
import argparse
from contextlib import redirect_stdout
import json
import re
import time
import wave
import sys

import numpy as np

from .background_dictation import BackgroundDictation


def peak_rss_native():
    try:
        import resource
    except ImportError:
        return None
    return resource.getrusage(resource.RUSAGE_SELF).ru_maxrss


def word_error_rate(reference, transcript):
    expected = re.findall(r"\w+", reference.lower())
    observed = re.findall(r"\w+", transcript.lower())
    previous = list(range(len(observed) + 1))
    for i, word in enumerate(expected, 1):
        current = [i]
        for j, item in enumerate(observed, 1):
            current.append(min(current[-1] + 1, previous[j] + 1, previous[j - 1] + (word != item)))
        previous = current
    return previous[-1] / max(1, len(expected))


def evaluate(audio, reference, decode, normalize, sample_rate=16000, window_s=10, realtime=True):
    audio = np.asarray(audio, dtype=np.float32).reshape(-1)
    if not len(audio) or not reference.strip():
        raise ValueError('A nonempty recording and reference transcript are required')
    reference = normalize(reference)
    decode(audio[:min(len(audio), 2 * sample_rate)])
    started = time.perf_counter()
    baseline = normalize(decode(audio) or '')
    baseline_seconds = time.perf_counter() - started
    worker = BackgroundDictation(decode, sample_rate=sample_rate, window_s=window_s)
    pcm = np.clip(audio * 32768, -32768, 32767).astype(np.int16)
    start = time.perf_counter()
    frame_size = max(1, sample_rate // 10)
    for offset in range(0, len(pcm), frame_size):
        if realtime:
            delay = start + offset / sample_rate - time.perf_counter()
            if delay > 0:
                time.sleep(delay)
        worker.feed(pcm[offset:offset + frame_size])
    if realtime:
        delay = start + len(pcm) / sample_rate - time.perf_counter()
        if delay > 0:
            time.sleep(delay)
    released = time.perf_counter()
    raw = worker.finish(len(pcm))
    segmented = normalize(raw) if raw else None
    segmented_seconds = time.perf_counter() - released
    return {
        'duration_seconds': len(audio) / sample_rate,
        'baseline': {'text': baseline, 'post_release_seconds': baseline_seconds,
                     'word_error_rate': word_error_rate(reference, baseline)},
        'segmented': {'text': segmented, 'fallback_required': segmented is None,
                      'post_release_seconds': segmented_seconds,
                      'word_error_rate': word_error_rate(reference, segmented) if segmented else None},
        'process_peak_rss_platform_units': peak_rss_native(),
        'speaker_isolation': 'requires separate labeled mixed-speaker evaluation',
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('wav', help='Mono 16 kHz, signed 16-bit PCM WAV')
    parser.add_argument('reference', help='UTF-8 file containing the exact spoken words')
    args = parser.parse_args()
    with wave.open(args.wav, 'rb') as source:
        if (source.getnchannels(), source.getsampwidth(), source.getframerate()) != (1, 2, 16000):
            parser.error('WAV must be mono, 16-bit PCM, 16 kHz')
        audio = np.frombuffer(source.readframes(source.getnframes()), dtype='<i2').astype(np.float32) / 32768
    with open(args.reference, encoding='utf-8') as source:
        reference = source.read()
    from voice.core import assistant
    if assistant._stt_backend != 'kroko':
        parser.error('Set LEKO_STT_BACKEND=kroko for this evaluation')
    def decode(segment):
        with assistant.TRANSCRIPTION_LOCK:
            prepared = assistant.prepare_audio_for_stt(segment)
            if prepared is None:
                return None
            result = assistant.get_stt().generate(prepared)
            return getattr(result, 'text', str(result)).strip()
    with redirect_stdout(sys.stderr):
        result = evaluate(audio, reference, decode, assistant.normalize_written_text)
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
