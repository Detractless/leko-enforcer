# Contract: kroko-background-dictation

## Goal
Transcribe completed portions with Kroko while a push-to-talk recording continues, then provide one complete, normalized transcript after release. Preserve full-turn fallback and existing voice protections.

## Domains
Domains: ui

## Acceptance criteria
- AC-001: A long recording begins Kroko decoding before release without blocking the audio callback.
  - evidence: tests/python/dictation/test_pipeline.py "test_decode_starts_during_nonblocking_capture"
  - breaker: Capture stalls during inference or decoding starts only after release.
- AC-002: Segmentation searches for a quiet point near the configurable 10-second evaluation target and accounts for every sample, including short tails.
  - evidence: tests/python/dictation/test_segments.py "test_pause_boundaries_and_all_tail_samples"
  - breaker: A boundary or short final fragment silently loses or duplicates audio.
- AC-003: Release and re-hold within the existing 150 ms grace yield one ordered final transcript and at most one router submission.
  - evidence: tests/python/dictation/test_pipeline.py "test_release_rehold_routes_once_in_order"
  - breaker: Re-holding creates duplicate turns or reorders segments.
- AC-004: Raw segment text is normalized once after joining, including times, dates, and durations across boundaries.
  - evidence: tests/python/dictation/test_pipeline.py "test_normalization_occurs_after_segment_join"
  - breaker: Per-segment formatting loses a cross-boundary expression.
- AC-005: Queue overflow, worker errors, or sample mismatch discard partial output and decode the retained full recording; fallback failure reports an error without routing partial text.
  - evidence: tests/python/dictation/test_fallback.py "test_failures_use_complete_recording_or_report_error"
  - breaker: An incomplete transcript is silently routed or fallback loses speech.
- AC-006: Cancellation, supersession, microphone errors, and shutdown prevent stale worker results from reaching the router.
  - evidence: tests/python/dictation/test_pipeline.py "test_stale_generations_never_route"
  - breaker: An earlier recording executes a rule after cancellation or replacement.
- AC-007: A recording reaching 10 minutes produces a visible or audible notice and processes captured audio without silently continuing or discarding it.
  - evidence: tests/python/dictation/test_limits.py "test_ten_minute_limit_notifies_and_preserves_audio"
  - breaker: The limit is reached without notice, loses captured audio, or continues consuming unbounded memory.
- AC-008: A transcript cut off by the recording limit cannot execute a rule without explicit user confirmation.
  - evidence: tests/python/dictation/test_limits.py "test_limit_transcript_requires_confirmation_before_action"
  - breaker: An incomplete command executes automatically after the limit.
- AC-009: Speaker isolation, energy gating, echo cancellation, and voiceprint behavior remain effective for segmented recording.
  - evidence: tests/python/dictation/test_voice_protection.py "test_segmented_capture_preserves_voice_protections"
  - breaker: A segment bypasses filtering or voiceprint handling.
- AC-010: Kroko decoding uses one worker and the recognizer remains loaded during decoding; the Phonon fallback remains selectable.
  - evidence: tests/python/dictation/test_pipeline.py "test_model_lifecycle_and_phonon_fallback"
  - breaker: Concurrent model access or idle unloading interrupts a segment, or Phonon cannot be selected.
- AC-011: An evaluation compares full-turn and segmented recognition on 10-second, 30-second, and long recordings, reporting post-release latency, peak memory, boundary accuracy, and speaker-isolation results.
  - evidence: tests/python/dictation/test_evaluation.py "test_evaluation_records_baseline_and_segmented_results"
  - breaker: The feature is presented as faster or equally accurate without comparable measurements.
- AC-012: Segmented transcription remains off by default until numerical quality and latency gates are recorded, approved, and met in a real push-to-talk test.
  - evidence: tests/python/dictation/test_rollout.py "test_segmented_mode_is_disabled_without_approved_gates"
  - breaker: Unvalidated segmented recognition is enabled by default.

## Checklist coverage
- UI-1 -> out-of-scope: No new screen is required; the limit notice uses an existing accessible feedback channel.
- UI-2 -> criterion:AC-007
- UI-3 -> criterion:AC-007

## Edge cases
- Empty input and silence produce no unintended router action -> AC-003
- Words, repeated words, names, websites, dates, or a tail shorter than 100 ms cross a boundary -> AC-002
- A recording has no quiet pause -> AC-002
- A segment is decoding when the user releases, cancels, or re-holds -> AC-003
- Queue saturation, decode failure, or a mismatched offset occurs halfway through -> AC-005
- A background speaker or quiet voice appears near a boundary -> AC-009
- The recording reaches the 10-minute limit mid-command -> AC-008

## Implementation boundaries
- Keep `voice/audio_io/`, `voice/normalization/`, `src/daemon/`, `src/blocker-extension/`, `src/page-regions/regions.mjs`, and `enforcers/` untouched. Integrate through existing capture interfaces from unprotected code.
- Keep every new or edited file under 350 lines, every changed directory at or below eight immediate entries, and new or edited files free of em dashes. Do not disturb the live daemon or protected paths.
- Use a bounded nonblocking handoff and a single background decoder. Retain full audio for fallback and existing voiceprint learning, with a tested memory limit. Do not persist audio or partial transcripts.
- Group new implementation under `voice/stt/` and focused tests under `tests/python/dictation/`, respecting directory limits. Adapt `voice/core/assistant.py` and `voice/session/runtime.py` through existing capture interfaces; split oversized code if needed.
- Run structure, full Python, Cargo workspace, and UI checks. Compare real recordings against the full-turn baseline and test the normal voice runtime without recording the user's screen.

## Out of scope
- Replacing Kroko or adding another recognition model.
- Fixing a missed pointer release or changing the green-to-thinking transition; those are separate issues.
- Changing daemon, extension, protected audio capture, or enforcement behavior.

## Decisions
- Use a 10-second evaluation target with quiet-point search | Starts background work earlier while preserving configurable context | REVERSIBLE
- Retain the full-turn path as fallback | Avoids silently routing incomplete transcripts | REVERSIBLE
- Stop at 10 minutes with notice and process captured audio | The user approved a bounded recording limit | REVERSIBLE
- Require confirmation before acting on a limit-truncated transcript | A truncated command may not reflect the user's complete intent | REVERSIBLE
- Keep the segmented path disabled by default until measured gates are approved and met | Accuracy and latency are not yet established | REVERSIBLE
