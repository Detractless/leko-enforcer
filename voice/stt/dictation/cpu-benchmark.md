# Run the Kroko CPU benchmark

From the extracted benchmark kit or the repository root, use Python 3.12 in a virtual environment. Install NumPy and the same sherpa-onnx build on each machine where available. For example:

```sh
python -m pip install numpy sherpa-onnx==2.0.3
python -m voice.stt.dictation.cpu_benchmark corpus --model-dir "PATH/TO/KROKO" --output full.json
python -m voice.stt.dictation.cpu_benchmark corpus --model-dir "PATH/TO/KROKO" --mode background --output background.json
```

The model folder must contain encoder.onnx, decoder.onnx, joiner.onnx and tokens.txt from Kroko XL English Offline. Obtain weights through the [publisher](https://huggingface.co/Banafo/Kroko-ASR-XL-EN-Offline). The kit contains the runner, reference audio and transcripts. To use a different corpus, pair each mono 16 kHz 16-bit PCM WAV with a UTF-8 TXT of the same stem.

Start with the defaults of four CPU threads, four decoder paths and three warm repetitions. For a comparison, run a fresh process with a new output filename and vary only one setting, such as `--threads 2` or `--beam 6`. Use `--device-label` for the chip or machine class. Keep power mode and system load consistent, reverse run order on subsequent comparisons, and use the same corpus and model hashes.

The full mode measures processing from the availability of the last audio sample through text normalization. Background mode delivers frames at recording speed, runs the repository's quiet-split decoder, and includes any full-recording fallback in its final delay. Both modes operate on supplied recordings. Microphone capture, UI, release grace, and routing are outside these timings. The timestamp-overlap research prototype is a separate algorithm.

The portable default uses energy and gain preparation. On machines with Leko's Alkove stack configured, add `--isolation` to time the application preparation stage including speaker isolation. Run both modes with the same settings and voiceprint for that comparison. A requested isolation pass that fails raises an error on the full-turn path. Sub-floor silence can be rejected before isolation is necessary.

Model initialization and first use are reported separately; file hashing can warm the OS disk cache. Each subsequent row includes CPU time, stage durations, release delay, fallback use, normalized text and word error rate. Stage durations include background work done before release and should not be added to the release delay. The summary weights word errors by reference length and reports the median and nearest-rank 95th percentile. A small corpus is a smoke check; use a held-out corpus for performance decisions.

Peak memory is the process lifetime high-water mark in bytes on macOS and Linux. On Windows install psutil for the optional peak working set measurement. An unavailable counter is reported as null. Reports contain transcripts; use shareable audio if you plan to distribute a report.

The supplied spoken fixtures derive from [Mini LibriSpeech](https://www.openslr.org/31/), by Vassil Panayotov and collaborators, under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The short case uses the first utterance of chapter 1272-135031. The medium and long cases concatenate utterances from 1272-135031 and 1462-170142 respectively with short silence intervals. These are read-speech fixtures.
