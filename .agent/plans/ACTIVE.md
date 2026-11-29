# Active plan: one "### <path>" entry per new code file (format: .agent/plans/TEMPLATE.md)
<!-- contract-required -->
This project builds new features under contracts (.agent/contracts/<feature>.md). A new code file needs an entry here whose
Feature has an open contract and whose Criterion names one of that contract's acceptance criteria.

### voice/stt/dictation/background_dictation.py
**Purpose:** Process bounded recording segments in a dedicated background worker with fallback accounting.
**Feature:** kroko-background-dictation
**Existing code checked:** `rg -n PipelinedChunker voice/stt` shows the existing chunker decodes synchronously and has no live capture integration.
**Failure paths:** Empty input produces no transcript, and a queue overflow or decode failure marks the recording for complete fallback.
**Criterion:** AC-001: A long recording begins Kroko decoding before release without blocking the audio callback.

### voice/stt/dictation/capture_adapter.py
**Purpose:** Connect recording frames and completed turns to the bounded background dictation worker.
**Feature:** kroko-background-dictation
**Existing code checked:** `rg -n PushToTalkDetector voice/audio_io/push_to_talk` shows the protected detector collects complete turns without a background decoder.
**Failure paths:** Empty captures are ignored, cancelled generations are discarded, and overflow retains the complete recording for fallback.
**Criterion:** AC-005: Queue overflow or worker failures use the complete recording instead of routing partial text.
**Split justification:** Frame capture adaptation and worker decoding have separate responsibilities and failure paths.

### voice/stt/dictation/integration.py
**Purpose:** Coordinate capture setup, shared model access, final assembly, and safe full-turn fallback.
**Feature:** kroko-background-dictation
**Existing code checked:** `rg -n transcribe_audio voice/core/assistant.py` shows the current path normalizes a completed full turn without segment lifecycle handling.
**Failure paths:** Missing workers use the original transcript path, and decoding failures fall back without routing partial text.
**Criterion:** AC-004: Raw segment text is normalized once after joining, including expressions across boundaries.
**Split justification:** Backend integration and final transcript assembly are separate from capture adaptation and worker scheduling.

### voice/stt/dictation/runtime_bridge.py
**Purpose:** Handle completed voice turns and connect background results to the existing response worker.
**Feature:** kroko-background-dictation
**Existing code checked:** `rg -n on_handsfree_speech voice/session/runtime.py` shows that transcription and routing currently share an almost full runtime file.
**Failure paths:** Empty, superseded, or failed recordings are not routed, and failed background decoding uses the complete recording.
**Criterion:** AC-003: Release and re-hold yield one ordered final transcript and at most one router submission.
**Split justification:** Turn dispatch is separate from capture adaptation, segmentation, and model lifecycle management.

### voice/stt/dictation/evaluation.py
**Purpose:** Compare retained full-turn and background recognition using supplied recordings and reference text.
**Feature:** kroko-background-dictation
**Existing code checked:** `rg -n BackgroundDictation voice/stt/dictation` shows no comparative recording evaluation.
**Failure paths:** Invalid audio is rejected and segmentation failures are reported as fallback, never as a successful segmented result.
**Criterion:** AC-011: An evaluation compares full-turn and segmented recognition on 10-second, 30-second, and long recordings.
**Split justification:** Measurement and reporting are independent of live capture and routing.

### voice/stt/dictation/cpu_benchmark.py
**Purpose:** Replay identical reference audio through Kroko on multiple CPU devices and report comparable timings and errors.
**Feature:** kroko-background-dictation
**Existing code checked:** `rg -n 'from voice.core import assistant' voice/stt/dictation` shows the evaluation CLI imports the live assistant and measures one recording without device or corpus fingerprints.
**Failure paths:** Invalid recordings and missing references stop the run. Failed background recognition includes the complete fallback cost.
**Criterion:** AC-011: An evaluation compares full-turn and segmented recognition on 10-second, 30-second, and long recordings.
**Split justification:** The portable CLI runs independently of the live microphone and UI dependencies.

### .github/workflows/dictation-benchmark.yml
**Purpose:** Run full-turn and background benchmarks on Linux and Windows with identical corpus and model, then publish comparable reports.
**Feature:** kroko-background-dictation
**Existing code checked:** `.github/workflows/structure.yml` only triggers on another branch and has no manual, Python, or Windows steps; `voice/stt/dictation/cpu-benchmark.md` documents the portable runner and its shared corpus.
**Failure paths:** A missing HF token, incomplete model download, or mismatched corpus/model fingerprints fails the job instead of publishing a comparison.
**Criterion:** AC-011: An evaluation compares full-turn and segmented recognition on 10-second, 30-second, and long recordings.
