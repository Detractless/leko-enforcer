# Background dictation for Kroko: technical assessment

## Recommendation

Adapt the existing archive's background chunking design to Leko's push-to-talk path. Kroko remains the only speech recognition model: each completed section is decoded by its existing offline recognizer while recording continues. This is segmented offline recognition, not a true streaming model. Retain the current full-turn path as a fallback and compare real recordings before making the new path the default.

## Existing pieces

| Piece | What it provides | Assessment |
| --- | --- | --- |
| `src-tauri/src/managers/transcription.rs` in the supplied archive | Background worker, quiet-point selection, ordered results, generation IDs and full-clip fallback | Adapt the design. The archive waits for 1.35 times the target window before selecting a split; a 10-second target first cuts after about 13.5 seconds. |
| `src-tauri/src/managers/audio.rs` in the supplied archive | Feeds recording frames into the worker's buffer | Adapt the feed pattern, but keep inference and blocking work off Leko's audio callback. |
| `voice/stt/kroko_recognizer.py` | Loads Kroko and decodes one complete 16 kHz segment using a fresh offline stream | Reuse sequentially in one worker. The official [sherpa-onnx offline API](https://github.com/k2-fsa/sherpa-onnx/blob/master/sherpa-onnx/python/sherpa_onnx/offline_recognizer.py) supports this per-segment flow. |
| `voice/stt/pipelined_chunker.py` | A fixed-window chunking prototype | Do not attach it to capture as-is: its transcription call runs synchronously under a lock and it is not connected to the live path. |
| `voice/core/alkove_isolator.py` and `voice/stt/spoken_to_written.py` | Speaker isolation, audio normalization, and written-text normalization | Preserve these protections and normalize the assembled transcript; validate segmentation against full-turn behavior. |

No local benchmark establishes a speedup or word accuracy for this design with Kroko. The archive's measurements are not evidence of Kroko performance on this machine.

## Proposed flow

1. On hold, create a capture generation with a bounded, nonblocking queue and one background worker. Continue the existing audio capture and echo cancellation.
2. Feed the worker the same post-echo-cancellation samples used by the existing turn, with ordered sample offsets. Do not run inference, model loading, isolation, or blocking waits in the microphone callback.
3. Begin with a configurable 10-second target. Search near the target for a low-energy boundary, allowing a small look-ahead. A quiet point is a heuristic, not proof that a word will not be cut. Compare non-overlapping cuts with overlap and boundary reconciliation on real recordings before choosing.
4. Decode completed sections serially on the worker while recording continues. Maintain explicit ownership of queued and in-flight ranges so no audio is lost or decoded twice.
5. On release, preserve the existing 150 ms release grace and re-hold behavior. Finish the in-flight work, process every remaining tail, combine results in order, apply written-text normalization, and send exactly one final transcript to the router.
6. If the worker fails, falls behind, its queue fills, offsets do not reconcile, or segmentation cannot preserve required protections, discard partial results and use the original complete audio through the existing full-turn path. Never silently drop a segment. If that fallback fails, report an error rather than routing partial text.
7. Fence all work by capture generation. Cancellation, a new turn, shutdown, and microphone errors must prevent stale results from reaching the router. Keep original audio available only for the existing turn lifecycle and voiceprint learning; do not add persistent audio or transcript storage.

## Critical design checks

- Leko's current `prepare_audio_for_stt` performs energy gating, normalization, and Alkove speaker isolation before Kroko. Per-segment isolation may differ from full-turn isolation, particularly for short sections and mixed speakers. Verify this on representative audio before treating segmented results as equivalent.
- Decode with a single worker unless safe sharing and lifecycle behavior are demonstrated. Prevent idle unloading while any decode is active.
- A bounded work queue does not bound the complete audio retained for fallback. Set and test an explicit recording memory limit with a clear, non-silent outcome when it is reached.
- The archive can cut through speech at its lowest-energy frame and omits tails at or below 100 ms. Preserve all audio and test word seams rather than carrying those behaviors forward.
- Keep partial transcripts away from rule execution. Only the final assembled transcript may enter the deterministic router, once per completed turn.
- This work does not by itself fix a missed mouse release or the pill staying green during transcription. Those need separate release-handling and UI-state fixes.

## Verification and rollout

1. Establish a whole-turn baseline using the same saved or synthetic test recordings and the existing Kroko path. Measure post-release time, total recognition time, peak memory, and transcript accuracy.
2. Test pauses, uninterrupted speech, words across boundaries, repeated words, names and domains, quiet voices, background speakers, final short tails, and silence. Compare assembled transcripts against the baseline and expected words; record misses and duplicates.
3. Test release during an in-flight decode, quick release and re-hold, cancellation, superseding turns, queue saturation, worker errors, model unload, and full-turn fallback. Assert exactly one final router submission and no stale results.
4. Test 10-second, 30-second, and long recordings on the actual device. Report post-release latency and accuracy for both modes rather than assuming a speedup.
5. Run the existing structure, Python, Rust, and UI checks. Enable the new path only after a real push-to-talk test with the normal voice runtime; retain a simple fallback to full-turn transcription.

## Open implementation details

The exact quiet threshold, overlap, queue capacity, and latency target should be selected from measured recordings. No separate recognition model is required. This document is an assessment, not an implementation.

## Sources

- Supplied archive: `/Users/calibro/Downloads/src-tauri-20261128T224703Z-1-001.zip`, especially `src-tauri/src/managers/transcription.rs`, `audio.rs`, and `actions.rs`.
- [sherpa-onnx offline recognizer API](https://github.com/k2-fsa/sherpa-onnx/blob/master/sherpa-onnx/python/sherpa_onnx/offline_recognizer.py).
- Leko's `voice/audio_io/capture_gate.py`, `voice/audio_io/push_to_talk/push_to_talk.py`, `voice/core/assistant.py`, and `voice/session/runtime.py`.
