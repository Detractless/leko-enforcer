# Contract: speaker-isolation-worker

## Goal
Speaker isolation runs in native Rust inside `leko-voice` (a child worker that calls the pinned alkove v0.5.0 crates directly) instead of spawning talk-venv Python on every turn, with the same verdicts and the same isolated audio as today. On push-to-talk turns with gain 1, isolation is mostly done before release, so release-to-isolated on 01-short drops from 665.7 ms to at most 50 ms.

## Domains
Domains: cli, data

## Acceptance criteria
- AC-001: Native isolation gives the same verdict and the same isolated 16-bit audio (same SHA-256) as today's Python path on the 3 s cut, 01-short, 02-medium and 03-long.
  - evidence: voice_rs/tests/isolation_worker/parity.rs "native_isolation_matches_python_reference"
  - breaker: Native output drifts from Python (float mode not plain IEEE, wrong options, wrong input or output quantization) and changes what STT hears or flips a verdict.
- AC-002: The verdict math (RMS, ratio, the 0.008 and 0.20 thresholds, the 640-sample gate at 0.003, the 16-bit rounding) matches numpy bit for bit.
  - evidence: voice_rs/tests/isolation_worker/parity.rs "verdict_math_matches_numpy_bits"
  - breaker: A plain running sum instead of numpy's pairwise sum moves an RMS by one bit and flips a chunk near 0.003 or a verdict near a threshold.
- AC-003: A changed `voiceprint.json` takes effect on the next turn without a restart, and both file shapes written by earlier versions (with or without a top-level `"voiceprint"` key) load.
  - evidence: voice_rs/tests/isolation_worker/parity.rs "native_voiceprint_reload_matches_reference"
  - breaker: The worker keeps using the old print after the user re-enrolls, or rejects a print file an earlier version wrote.
- AC-004: A missing, wrong-size or wrong-hash model file, a missing or corrupt voiceprint, a print from another Timbre model, or a worker that dies halfway through a request lets the turn go on unisolated (today's fail-open) with one plain log line, within the 10 s limit, and never starts Python.
  - evidence: voice_rs/tests/isolation_worker/main.rs "isolation_worker_failures_fail_open"
  - breaker: A corrupt model loads garbage, the turn hangs or the UI crashes, or a native failure silently starts the Python path.
- AC-005: Push-to-talk start launches the worker in the background; at most one worker runs, and a turn that arrives before the worker is ready waits for it instead of starting a second.
  - evidence: voice_rs/tests/isolation_worker/main.rs "ptt_start_prespawns_isolation_worker_once"
  - breaker: Two workers start, or the models load only after release.
- AC-006: After 300 s with no turn the worker exits and holds 0 MiB, but it is never stopped while a turn is in progress.
  - evidence: voice_rs/tests/isolation_worker/main.rs "isolation_idle_unload_never_kills_inflight_request"
  - breaker: The idle reaper kills a worker mid-request, or the worker never exits and keeps its memory.
- AC-007: Isolating during the hold gives the same output and verdict as the batch path on gain-1 turns, fed in 50 ms blocks and also after a cold start whose first push is a 1.5 s backlog.
  - evidence: voice_rs/tests/isolation_worker/streaming.rs "streamed_isolation_matches_batch"
  - breaker: Samples are lost or doubled at block edges or during catch-up, so the streamed audio differs from the batch audio.
- AC-008: A turn whose gain is not 1, whose fed samples are not an exact prefix of the final recording, or that is cancelled or replaced by a new press drops the stream and uses the batch path.
  - evidence: voice_rs/tests/isolation_worker/streaming.rs "stream_falls_back_on_gain_or_prefix_mismatch"
  - breaker: Raw-audio stream output is used for a gained turn, or audio from an old turn mixes into a new one.
- AC-009: A speed probe records cold, warm median and p95 isolation time per clip before and after, and 01-short release-to-isolated on a gain-1 turn is at most 50 ms warm median.
  - evidence: voice_rs/tests/isolation_worker/streaming.rs "isolation_turn_speed_probe"
  - breaker: The feature is called faster without a measurement, or streaming is silently off and release still waits for the full compute.
- AC-010: The quiet-turn order (isolate raw audio, then apply the gain) is used only when its 12-case gate passes: same verdict in 12 of 12 and normalized-word WER not above today's on every case.
  - evidence: voice_rs/tests/isolation_worker/streaming.rs "gain_first_gate"
  - breaker: The new order ships while it flips a verdict or makes a transcript worse.
- AC-011: `LEKO_ISOLATION_NATIVE=0` sends every turn back to today's Python spawn; with the native path on, no talk-venv process starts.
  - evidence: voice_rs/tests/isolation_worker/main.rs "native_kill_switch_uses_python_oneshot"
  - breaker: The kill switch is ignored, or the native path still needs talk-venv to run.
- AC-012: The alkove crates come from commit `75ea3e1f25fe81ed82a3202529fc458cdea0813a` only, pull in no third-party crates, and the `fma` feature is off.
  - evidence: voice_rs/tests/isolation_worker/main.rs "alkove_dependency_is_pinned_and_minimal"
  - breaker: A moving branch or tag, a crates.io copy, an extra dependency, or `fma` sneaks into the build and changes the numbers.
- AC-013: Bad arguments, a malformed request or an empty recording never crash the worker: bad input gets an error line on stderr and a non-zero exit, an empty recording gets a plain REJECT line on stdout, and the turn goes on unisolated.
  - evidence: voice_rs/tests/isolation_worker/main.rs "isolation_worker_rejects_bad_request"
  - breaker: A short or garbled request makes the worker panic, hang, or write a half answer that the client trusts.

## Checklist coverage
- CLI-1 -> criterion:AC-013
- CLI-2 -> criterion:AC-013
- CLI-3 -> criterion:AC-013
- DATA-1 -> out-of-scope: the native path writes no files; isolated audio goes back over a pipe, and the kill-switch Python path keeps today's temp WAV unchanged.
- DATA-2 -> criterion:AC-004
- DATA-3 -> criterion:AC-003

## Edge cases
- An empty recording (0 samples) or pure silence -> AC-013
- A truncated, wrong-size or wrong-hash `.alk` file in the model folder -> AC-004
- `voiceprint.json` missing, corrupt, or made by another Timbre model -> AC-004
- `voiceprint.json` rewritten between two turns -> AC-003
- The worker crashes or is killed halfway through a request -> AC-004
- The user releases before the worker has finished loading (cold-start backlog) -> AC-007
- The user cancels or presses again while the stream is running -> AC-008
- A quiet turn (gain not 1) -> AC-008
- 03-long (a different reader) still rejects, as today -> AC-001
- Native output is not bit-identical to Python on some clip -> out-of-scope: not accepted under this contract; step 2 stops and the user decides on the tolerance bar written in the plan.

## Implementation boundaries
- New code goes in `voice_rs/src/isolation/` (at most 8 files) and new tests in `voice_rs/tests/isolation_worker/` (`main.rs`, `parity.rs`, `streaming.rs`, `python_reference.json`). Edited: `voice_rs/Cargo.toml`, `Cargo.lock`, `voice_rs/src/{main,ui_bridge,replies,audio,lib}.rs`.
- Every code file stays under 350 lines and every folder at or under 8 files; no em or en dashes; release builds only.
- The only network use is the one-time fetch of the pinned alkove commit. The user's voiceprint is never copied into the repo; `python_reference.json` holds hashes, numbers and verdicts only.
- LaunchAgents and the live daemon are not touched; Leko is not restarted unless the user asks.

## Out of scope
- Changing the thresholds (0.008, 0.20, 0.003) or fixing the 03-long REJECT.
- Voiceprint enrollment and learning, which stay outside `leko-voice`.
- Focus quality, the `fma` feature, and any change to the alkove source.
- Deleting the Python fallback; that is a later, separate change.

## Decisions
- Native Rust worker calling alkove-core and alkove-engine directly, no Python worker | removes the talk-venv dependency and about 70 ms of Python start and model load per turn | REVERSIBLE
- Child process `leko-voice --isolation-worker`, not a thread in the UI process | 0 MiB when idle, a crash cannot take down the UI, cancel is a kill, same pattern as the STT worker | REVERSIBLE
- Git dependency pinned by commit, not copied into the repo | core and native are not on crates.io, and copied files would break the line and folder rules | REVERSIBLE
- Models read from `~/Library/Application Support/Leko/models/alkove-0.5.0/` with a size and sha256 check at each worker start | the Python cache can be purged by macOS; one hash per start is hidden by prespawn | REVERSIBLE
- Bit-identical gate against Python; if it fails, one retry with alkove-core at `opt-level = "s"`, then stop for the user | the wheel was built that way, and any drift must be a user choice | REVERSIBLE
- A native failure fails open like today and never starts Python on its own; Python runs only with `LEKO_ISOLATION_NATIVE=0` | keeps the live path free of talk-venv | REVERSIBLE
- Native isolation and streaming are on by default once their gates pass, each with its own off switch | the kill switches make it safe to undo without a rebuild | REVERSIBLE
