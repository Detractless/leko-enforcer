"""Replay a folder of paired 16 kHz mono PCM WAV and UTF-8 TXT files on a CPU."""
import argparse
from contextlib import redirect_stdout
import hashlib
from importlib.metadata import version
import json
import math
import os
from pathlib import Path
import platform
import re
from statistics import median
import sys
from time import perf_counter, process_time, sleep
import wave

import numpy as np

from ...core.alkove_isolator import AlkoveIsolator, normalize_quiet_speech, prepare_audio_for_stt
from ..kroko_recognizer import KrokoRecognizer
from ..spoken_to_written import normalize_written_text
from .background_dictation import MIN_BACKGROUND_S, MIN_PAUSE_S, BackgroundDictation
from .evaluation import peak_rss_native, word_error_rate

RATE = 16000
MODEL_FILES = ('encoder.onnx', 'decoder.onnx', 'joiner.onnx', 'tokens.txt')


class RequiredIsolator(AlkoveIsolator):
    """Prevent an unavailable isolation backend from being timed as a successful run."""

    def isolate(self, audio, sample_rate=RATE):
        cleaned, used = super().isolate(audio, sample_rate)
        if not used:
            raise RuntimeError('Alkove isolation was requested but did not process the audio')
        return cleaned, used


def fingerprint(path):
    digest = hashlib.sha256()
    with path.open('rb') as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b''):
            digest.update(chunk)
    return digest.hexdigest()


def read_case(path):
    with wave.open(str(path), 'rb') as stream:
        if (stream.getframerate(), stream.getsampwidth(), stream.getnchannels()) != (RATE, 2, 1):
            raise ValueError(f'{path.name} requires mono 16 kHz signed 16-bit PCM')
        count = stream.getnframes()
        samples = np.frombuffer(stream.readframes(count), dtype='<i2')
        if not count or len(samples) != count:
            raise ValueError(f'{path.name} contains empty or truncated audio')
    reference = path.with_suffix('.txt').read_text(encoding='utf-8-sig').strip()
    if not re.search(r'\w', reference):
        raise ValueError(f'{path.name} needs a reference containing words')
    return samples, reference


def replay(samples, decode):
    worker = BackgroundDictation(decode, sample_rate=RATE, min_s=MIN_BACKGROUND_S,
                                 min_pause_s=MIN_PAUSE_S)
    begin = perf_counter()
    try:
        for offset in range(0, len(samples), 1280):
            end = min(offset + 1280, len(samples))
            sleep(max(0, begin + end / RATE - perf_counter()))
            worker.feed(samples[offset:end])
        released = perf_counter()
        return worker.finish(len(samples)), released
    finally:
        worker.cancel()


def run_turn(model, samples, reference, mode, prepare=normalize_quiet_speech):
    stages = dict(preparation_s=0.0, recognition_s=0.0)

    def decode(audio):
        started = perf_counter()
        prepared = prepare(audio)
        ready = perf_counter()
        stages['preparation_s'] += ready - started
        if prepared is None:
            return ''
        raw = model.generate(prepared)
        stages['recognition_s'] += perf_counter() - ready
        return raw

    cpu_start = process_time()
    released = perf_counter()
    raw = None
    if mode == 'background':
        raw, released = replay(samples, decode)
    fallback = mode == 'background' and not raw
    if mode == 'full' or fallback:
        raw = decode(samples.astype(np.float32) / 32768)
    start = perf_counter()
    written = normalize_written_text(raw)
    done = perf_counter()
    cpu = process_time() - cpu_start
    expected = normalize_written_text(reference)
    return dict(**stages, normalization_s=done-start, release_to_text_s=done-released,
                cpu_s=cpu, fallback=fallback, exact_written_match=written == expected,
                written_wer=word_error_rate(expected, written), reference_words=len(re.findall(r'\w+', expected)),
                normalized_text=written, audio_s=len(samples)/RATE)


def summary(rows):
    delays = sorted(row['release_to_text_s'] for row in rows)
    words = sum(row['reference_words'] for row in rows)
    return dict(turns=len(rows), median_release_s=median(delays),
                p95_release_s=delays[math.ceil(.95 * len(delays))-1],
                written_wer=sum(row['written_wer'] * row['reference_words'] for row in rows)/words,
                exact_written_matches=sum(row['exact_written_match'] for row in rows),
                fallbacks=sum(row['fallback'] for row in rows))


def peak_bytes():
    native = peak_rss_native()
    if sys.platform == 'darwin':
        return native
    if sys.platform.startswith('linux') and native is not None:
        return native * 1024
    if sys.platform == 'win32':
        try:
            import psutil
            return psutil.Process().memory_info().peak_wset
        except (ImportError, AttributeError):
            pass
    return None


def positive(value):
    number = int(value)
    if number < 1:
        raise argparse.ArgumentTypeError('expected a positive integer')
    return number


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('corpus', type=Path)
    parser.add_argument('--model-dir', type=Path, default=os.environ.get('LEKO_KROKO_MODEL_DIR'))
    parser.add_argument('--mode', choices=('full', 'background'), default='full')
    parser.add_argument('--threads', type=positive, default=4)
    parser.add_argument('--beam', type=positive, default=2)
    parser.add_argument('--repeat', type=positive, default=3)
    parser.add_argument('--isolation', action='store_true', help='Use locally configured Alkove isolation')
    parser.add_argument('--device-label', default='', help='Optional hardware description')
    parser.add_argument('--output', type=Path, help='Write UTF-8 JSON instead of printing it')
    args = parser.parse_args()
    if args.model_dir is None:
        parser.error('supply --model-dir or LEKO_KROKO_MODEL_DIR')
    if args.output and args.output.suffix.lower() != '.json':
        parser.error('--output must be a .json file')
    paths = sorted(args.corpus.glob('*.wav'))
    if not paths:
        parser.error('corpus must contain at least one .wav and matching .txt')
    directory = args.model_dir.expanduser()
    try:
        models = {name: fingerprint(directory/name) for name in MODEL_FILES}
        cases = {}
        for path in paths:
            read_case(path)
            cases[path.stem] = dict(wav_sha256=fingerprint(path),
                                    reference_sha256=fingerprint(path.with_suffix('.txt')))
        start = perf_counter()
        model = KrokoRecognizer(directory, threads=args.threads, beam=args.beam)
        load_s = perf_counter() - start
        prepare = normalize_quiet_speech
        if args.isolation:
            isolator = RequiredIsolator()
            def prepare(audio):
                with redirect_stdout(sys.stderr):
                    return prepare_audio_for_stt(audio, isolator)
        samples, reference = read_case(paths[0])
        first = dict(case=paths[0].stem, **run_turn(model, samples, reference, args.mode, prepare))
        rows = []
        for index in range(args.repeat):
            for path in paths:
                samples, reference = read_case(path)
                rows.append(dict(case=path.stem, repetition=index+1,
                                 **run_turn(model, samples, reference, args.mode, prepare)))
        report = dict(schema_version=1, device=dict(label=args.device_label, os=platform.system(),
                      release=platform.release(), arch=platform.machine(), processor=platform.processor(),
                      logical_cpus=os.cpu_count()), python=platform.python_version(),
                      sherpa_onnx=version('sherpa-onnx'), numpy=np.__version__,
                      settings=dict(provider='cpu', threads=args.threads, beam=args.beam, mode=args.mode,
                                    preparation='alkove' if args.isolation else 'energy_only',
                                    replay='file', repeats=args.repeat, min_background_s=MIN_BACKGROUND_S,
                                    min_pause_s=MIN_PAUSE_S),
                      model_sha256=models, corpus=cases, model_init_s=load_s, first_turn=first,
                      warm_summary=summary(rows), turns=rows, process_peak_rss_bytes=peak_bytes())
        encoded = json.dumps(report, indent=2, allow_nan=False)
        if args.output:
            args.output.write_text(encoded+'\n', encoding='utf-8')
        else:
            print(encoded)
    except (OSError, RuntimeError, ValueError, wave.Error, EOFError) as error:
        parser.exit(1, f'Benchmark failed: {error}\n')


if __name__ == '__main__':
    main()
