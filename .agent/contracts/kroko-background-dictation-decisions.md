# Background dictation decision page

The user approved the 10-minute limit and the 10-second evaluation target in the draft. A truncated command should require confirmation before it can execute.

1. What numerical quality and post-release latency thresholds should enable the feature by default? Recommendation: measure the existing full-turn baseline first, then set thresholds against representative recordings before enabling it.

## Evaluation status

- The feature is opt-in with `LEKO_BACKGROUND_DICTATION=1` and remains off by default.
- The comparison tool accepts a mono 16 kHz PCM WAV and a reference transcript: `python -m voice.stt.dictation.evaluation recording.wav reference.txt`.
- Generated speech at 11.18, 36.55, and 60.92 seconds produced complete transcripts. The first measurements ran the full-turn baseline cold, followed by the segmented run warm, so their latency difference is not a fair comparison.
- A repeated 36.55-second synthetic sample with a warmed model took 2.54 seconds after release for the full turn and 0.93 seconds for segmented decoding. This is one generated-voice sample, not a real-world quality gate.
- The 60.92-second comparison peaked at about 1.86 GB for the whole process. That peak includes model loading and both evaluation paths, so it is not a per-path memory measurement.
- Representative recordings, boundary-specific accuracy, mixed-speaker isolation, peak memory by path, and a real push-to-talk run remain outstanding. Synthetic speech does not establish rollout readiness.
- All 41 legacy JavaScript voice tests also fail on an untouched `main` snapshot; many import module paths removed from the current layout.

## Progressive rechecking experiment

- Rechecked increasing prefixes every five seconds and decoded the complete recording after release, using warmed Kroko and the existing energy normalization without speaker isolation.
- Two LibriSpeech samples, assembled from aligned read-speech utterances, contained 39.05 and 63.24 seconds of audio. Full final rechecks had zero word errors against their published references; segmented decoding had one error on each sample.
- Final recheck wait after release was 0.77 and 1.22 seconds respectively. The earlier 39-second segmented evaluation took 0.10 seconds after release; the 63-second segmented result was measured in a separate non-real-time run, so its release delay was not measured.
- Peak process memory was approximately 0.80 GB and 1.82 GB respectively. This includes the model and repeated inference allocations, not incremental overhead alone.
- Results do not establish a guarantee or live performance: samples were read speech, speaker isolation was disabled, and rechecking costs rise with recording length. No progressive rechecking has been added to the app.

## Overlapping-window experiment

- Tested 20- and 30-second windows advancing every 10 seconds, with a simple word-alignment join and a final window decoded after release. This was an offline simulation, assuming earlier windows finished before release; speaker isolation was disabled.
- On the 39.05-second sample both windows had one word error; final-window compute took 0.24 and 0.46 seconds respectively. On the 63.24-second sample the 20-second window had one error in 0.32 seconds; the 30-second window had no errors in 0.44 seconds.
- All four joins succeeded on these samples. This does not establish robust joining for repeated or omitted words. Process peak was approximately 0.86 GB across the runs and does not isolate each configuration.
- Results are not live latency or proof of zero errors. No overlapping-window implementation has been added to the app.

## Token-timestamp join experiment

- Compared two prototype joins on identical 30-second windows advanced every 10 seconds. One used recognized-token timestamps to choose the midpoint of overlapping audio; the other used the earlier text-only alignment. Both used a single warmed Kroko XL model, energy normalization, and no speaker isolation.
- Three constructed LibriSpeech inputs used two speakers: 38.24 seconds of utterances joined without added silence; a 54.42-second sample repeating one utterance five times; and 41.45 seconds from another speaker joined without added silence. They are read speech, not verified continuous or mixed-speaker recordings.
- Word error rates, full turn / timestamp join / text-only join: first sample 1.00% / 1.00% / 1.00%; repeated sample 3.85% / 3.85% / 42.31%; second speaker 0.00% / 2.54% / 0.00%.
- Timestamp joins avoided much of the text-only repeated-phrase failure, but introduced errors for the second speaker. The final window took approximately 0.39 to 0.48 seconds of decoding and joining in this offline simulation; this is not end-to-end live release latency.
- Token timestamps were assigned to words by their first recognized character; their alignment against real word boundaries was not independently verified. The prototype is not a robust joining algorithm and has not been integrated into the app.

### Error investigation

- The second speaker's apparent timestamp-join error was caused by the experimental tokenizer stripping an apostrophe before normalization. As a result, the normalizer could not convert the spoken clock expression to its written form. The disputed expression was not at either join.
- Preserving apostrophes in the temporary prototype reduced that sample's measured word error rate from 2.54% to 0.00%. The first and repeated samples remained at 1.00% and 3.85%, matching their full-turn results; the repeated error was the same recognition substitution in each repetition.
- This did not validate all punctuation, times, dates, repeated-word joins, timestamp accuracy, or live behavior. The prototype still discards other punctuation, so it is unsuitable for integration without further work. No app code was changed.

### Punctuation-preserving join follow-up

- A revised temporary prototype preserves raw punctuation and requires a time-matched overlapping anchor. Focused tests covered apostrophes, numeric times, dates, hyphens, repetitions, disagreement on action words, and missing or out-of-order timestamps; six tests passed.
- With conservative disagreement checks, it matched full-turn word error rates on two of the three constructed speech samples. It rejected the repeated-phrase sample and would need full-recording fallback. The rejected sample contained repeated matching text and differing token timestamps, so accepting it blindly would be unsafe.
- Tests did not establish reliable timestamp alignment, performance on natural continuous dictation, live release latency, or safety on arbitrary commands. The prototype and its stricter check were not integrated into the app; no default behavior changed.

### Repeated-phrase follow-up

- The rejected repeated sample included a word near the beginning of an overlap that the later window did not recognize. The prototype now tolerates disagreements near window edges while requiring time-matched agreement in the overlap interior. The 2.5-second margin is a test setting, not a validated safety threshold.
- The revised prototype matched full-turn word error rates for all three existing constructed samples, including the repeated phrase. Nine focused checks passed, including omitted or changed action words, intentional repetition, punctuation, and malformed timestamps.
- The existing full-recording fallback passed isolated tests, including failure propagation. A constructed test also passed a real prototype join error into the existing fallback handler and confirmed it used the original full audio. Ten focused tests passed. The prototype is not wired to live capture, so end-to-end live fallback remains unverified. Edge disagreements are not proof of correctness; representative live, mixed-speaker, ambiguity, and regression testing remain necessary before integration.

### Same-audio timing comparison

- A warmed Kroko recognizer processed the same 39.045-second LibriSpeech sample in a real-time playback simulation. Full-turn processing after release, including normalization, took 0.736 seconds; the overlapping prototype, including the final window, timestamp join, normalization, and worker completion, took 0.654 seconds after simulated release.
- Full-turn word error rate was 0%; the prototype had 1%, with no fallback. The process peak memory was about 0.88 GB across both methods combined, not a per-method measurement.
- This one simulation used energy normalization without speaker isolation or the real microphone, UI, and routing path. The figures are not an exact app measurement or a representative speed estimate. No application behavior changed.
