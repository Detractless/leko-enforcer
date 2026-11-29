# Draft contract: background dictation with Kroko

The user approved this draft and the 10-minute limit. It does not open or lock a contract and does not authorize implementation.

## Goal

While a person holds the pill and continues speaking, transcribe earlier portions of the same recording in the background. On release, combine the portions and the remaining audio into one final transcript for Leko, using the existing Kroko model.

## Scope and guardrails

- Keep `voice/audio_io/`, `voice/normalization/`, `src/daemon/`, `src/blocker-extension/`, `src/page-regions/regions.mjs`, and `enforcers/` untouched. Integrate through the existing push-to-talk interfaces from unprotected code.
- Retain Kroko as the default and the existing `LEKO_STT_BACKEND=phonon` fallback. Preserve current full-turn transcription as a fallback.
- Keep new and edited files below 350 lines, changed directories at or below eight immediate entries, and new or edited files free of em dashes. Do not disturb the live daemon or protected paths.
- Do not add persistent audio or partial-transcript storage. Preserve the existing voiceprint and echo-cancellation behavior.

## Acceptance criteria

1. **Background work:** A long push-to-talk recording starts decoding complete sections before release, while capture continues. The audio callback never runs inference or waits for it.
2. **Pause-aware cuts:** A configurable target starts at 10 seconds for evaluation. Segmentation searches around the target for a quiet point and accounts for all samples, including very short final tails. An uninterrupted sentence has an explicit safe boundary strategy; no claim of perfect silence detection is made.
3. **One final action:** Release, including the existing 150 ms grace and re-hold behavior, produces one ordered final transcript and at most one router submission. Partial transcripts never execute rules.
4. **Voice protection:** Echo cancellation, energy gating, speaker isolation, and voiceprint behavior remain effective. Compare segmented and full-turn paths for quiet voices and background speakers; do not enable segmented output by default if these checks fail.
5. **Text formatting:** Assemble raw section transcripts before applying `normalize_written_text` once, including numbers, dates, and durations across a boundary.
6. **Failure and cancellation:** A decode failure, queue overflow, or sample-accounting mismatch discards partial output and uses the retained complete recording. If full-turn decoding also fails, report an error without routing partial text. Cancellation, supersession, microphone errors, and shutdown cannot deliver stale results.
7. **Bounded resources:** Use a bounded queue and a documented recording memory limit. At the limit, signal the condition and process captured audio or report an error; never silently discard speech or continue an unbounded recording.
8. **Model lifecycle:** Use one decoding worker unless concurrent safety is proven. Do not unload or replace the recognizer while a decode is active. The Phonon fallback remains usable.
9. **Measured rollout:** Compare the existing full-turn path and the segmented path on the same representative 10-second, 30-second, and long recordings. Record post-release latency, peak memory, missing or repeated words, and speaker-isolation outcomes. Enable by default only after the agreed quality and latency gates pass and the normal live app has been checked.

## Evidence and tests

- Add focused tests under a dedicated `tests/python/dictation/` folder for nonblocking capture, section ordering, quiet and uninterrupted boundaries, short tails, cross-boundary formatting, cancellation, worker errors, queue saturation, memory limits, fallback, and exactly-once routing.
- Test release while decoding is in flight, quick re-hold during grace, model unload, new captures, and shutdown. Assert no sample gaps, duplicate router actions, or stale results.
- Compare segmented and full-turn transcripts on representative clean, quiet, and mixed-speaker recordings, including repeated words, names, websites, times, and durations. Record each result and the acceptance thresholds before enabling the feature.
- Run the structure check, relevant Python tests and full Python suite, Cargo workspace tests, and UI tests. Verify the feature in the normal voice runtime without recording the user's screen.

## Planned implementation areas

- Add a small, dedicated worker and segmentation module under `voice/stt/`, grouped in a subfolder if needed to preserve directory limits.
- Adapt `voice/core/assistant.py` and `voice/session/runtime.py` through existing capture interfaces. Split existing code into focused modules if needed to stay below the file limit.
- Add representative fixtures and tests under `tests/python/dictation/`; do not commit private recordings or model weights.
- Keep the new path off by default until the measured rollout criteria are approved and met.

## Edge cases

- A phrase begins or ends on a segment boundary, including a final tail shorter than 100 ms.
- Speech continues without a quiet pause, or a pause appears inside a word.
- The user releases while a segment is decoding, then re-holds within the grace period.
- A new turn supersedes a worker, the queue fills, or the model fails mid-turn.
- The speaker changes or the user's voice is quiet near a segment boundary.

## Out of scope

- Replacing Kroko with a different or additional recognition model.
- Changing the pill's green-to-thinking transition or fixing a lost pointer release. Those are separate issues identified in the earlier investigation.
- Changing daemon, browser extension, audio capture implementation, or enforcement behavior.

## Decisions for review

1. **Initial target:** Start evaluation with 10-second target sections and a short look-ahead. This balances early work with context; measure before choosing the production value. Reversible.
2. **Fallback:** Keep the complete recording until the turn finishes and fall back to full-turn decoding on any worker or sample mismatch. This favors completeness. Reversible.
3. **Memory limit:** The user approved a 10-minute recording limit, with a visible or audible notice and processing of captured audio at the limit. Reversible.
4. **Quality and latency gates:** Select numerical thresholds after baseline measurements; do not enable by default until they are recorded and met. Reversible.

## Reference

See `kroko-dictation-assessment.md` in this directory and the supplied `src-tauri-20261128T224703Z-1-001.zip`. The archive's quiet-point search is a heuristic and its 100 ms tail cutoff must not be carried over as silent loss.
