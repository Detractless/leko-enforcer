# Optimization plan: leko-enforcer / voice_rs

- Project: leko-enforcer (scope: voice_rs, package `leko-voice`)
- Standard version: 1.6.0
- Layers in scope: L1 (persistent STT worker, idle unload, pre-spawn), L3 (background chunking of long recordings)
- Review: `~/.claude/skills/rust-ai-optimization/reviews/leko-enforcer-2026-12-06.md` (STT-03 VIOLATED; STT-01, 02, 04, 05, IDLE-03, IDLE-05 MISSING)

## Baseline

Measured on 2026-12-06 on `main` at `dc63376`. Raw numbers: `baseline-stt.json`; transcripts: `baseline-transcripts.json` (both in this folder). Today every turn runs `audio.rs:296-325`: write a temp WAV, spawn `~/bin/sherpa-onnx-offline` (defaults: 2 threads, greedy search), wait, parse the last JSON line. `workers.rs:154` hard-codes `is_loaded` to false.

- metric: STT wall time per push-to-talk turn on `tests/fixtures/dictation-corpus/01-short.wav` (10.9 s of speech), spawn to transcript, warm median, ms (lower is better)
- baseline: 1441 ms
- probe command: `speed_probe cold-warm 11 -- ~/bin/sherpa-onnx-offline --tokens=$M/tokens.txt --encoder=$M/encoder.onnx --decoder=$M/decoder.onnx --joiner=$M/joiner.onnx tests/fixtures/dictation-corpus/01-short.wav` with `M="$HOME/Library/Application Support/Leko/models/kroko-asr-xl-en-offline"`; `speed_probe` is built from `~/.claude/skills/rust-ai-optimization/modules/rust/speed-probe` with `cargo build --release`
- machine: Apple M4 (4 performance + 6 efficiency cores), 16 GB RAM, macOS 15.6.1. The running `leko enforce`, `leko-daemon`, `leko-voice --ui` and `leko-pill` stayed up and untouched.
- runs: 11 per clip; run 1 is reported apart as the cold run, median and p95 come from runs 2 to 11

| Clip | Speech | First run | Warm median | Warm p95 | Child peak RSS |
|---|---|---|---|---|---|
| first 3 s of 01-short | 3.0 s | 1500 ms | 1389 ms | 1671 ms | 756 MB |
| 01-short | 10.9 s | 1467 ms | 1441 ms | 1840 ms | 781 MB |
| 02-medium | 39.0 s | 1956 ms | 1935 ms | 2142 ms | 999 MB |
| 03-long | 63.2 s | 3157 ms | 2740 ms | 3163 ms | 1890 MB |

Load vs decode, from sherpa's own `recognizer created in` and `Elapsed seconds` lines (6 runs, warm median of runs 2 to 6):

| Clip | Wall | Model load | Decode | Load share | Decode share | WER vs `.txt` |
|---|---|---|---|---|---|---|
| 3 s | 1.326 s | 1.239 s | 0.044 s | 93% | 3% | no reference |
| 01-short | 1.459 s | 1.266 s | 0.139 s | 87% | 10% | 0.0385 |
| 02-medium | 1.799 s | 1.200 s | 0.557 s | 67% | 31% | 0 |
| 03-long | 2.822 s | 1.319 s | 1.407 s | 47% | 50% | 0 |

Options checked with the same tool (card 6), warm decode only:

| Option | 01-short | 02-medium | 03-long | WER |
|---|---|---|---|---|
| 2 threads, greedy (today) | 0.139 s | 0.557 s | 1.407 s | 0.0385 / 0 / 0 |
| 4 threads, greedy | 0.101 s | 0.466 s | 1.271 s | same |
| 4 threads, beam 2 | 0.159 s | 0.473 s | 1.011 s | same |

Notes on the numbers:

- The checklist says Kroko init is 0.68 to 0.80 s on M4. Here it is 1.20 to 1.32 s. Why is not measured (guess: a different binary build, or page-cache pressure with the disk 97 percent full).
- Not measured: the per-turn Python speaker-isolation spawn (`ui_bridge.rs:179-220`, 10 s timeout). It is out of scope here and is the likely next pass.
- Load vs decode times come from the scratch script `split-probe.mjs` (session scratchpad, not kept). Step 1 replaces it with a Rust harness in the repo.

## Bottleneck ranking

Shares of the 01-short warm wall time (1.459 s, load vs decode table above).

| Rank | Stage | Share of time (%) | Evidence |
|---|---|---|---|
| 1 | Kroko recognizer load on every turn (one `sherpa-onnx-offline` spawn per utterance) | 86.8 | 1.266 of 1.459 s; 87 to 93 percent on clips up to 10.9 s; spawn at `voice_rs/src/audio.rs:296-325`, called from `workers.rs:140-152`, `is_loaded` false at `workers.rs:154` |
| 2 | Whole-clip decode after release | 9.5 | 0.139 s on 10.9 s; grows to 31 percent (0.557 s) on 39 s and 50 percent (1.407 s) on 63 s; no chunker anywhere in `voice_rs` |
| 3 | Process start, temp WAV write and read, output parse | 3.7 | wall minus load minus decode (0.054 s); WAV writer `audio.rs:135-157`, parse `audio.rs:332-347` |

## Steps

All steps go on a new branch `opt/voice-stt` cut from `main` at `dc63376`, one commit each. `voice_rs/src` already holds 8 files and `tests/guardrails.rs` fails at 9, so new code goes in a new subfolder `voice_rs/src/dictation/` (at most 8 files; named after the open contract `kroko-background-dictation` so the folder rule passes). Step 1 is a guard and goes first.

| # | Change | Parity | Targets rank | Checklist IDs |
|---|---|---|---|---|
| 1 | Move the one-shot path (`run_sherpa_offline`, `run_sherpa_offline_cancellable`, the WAV writer and the output parse) out of `audio.rs` (348 lines, 2 lines of room) into new `voice_rs/src/dictation/oneshot.rs` with `dictation/mod.rs`; no behavior change. Add new `voice_rs/tests/stt_persistent_worker.rs` (the tests folder goes from 7 to 8 files) with an ignored speed harness `stt_turn_speed_probe`: times `SttBackend::transcribe_primary` on the first 48000 samples of 01-short and on the 3 fixtures, 11 runs each, run 1 reported apart, median and p95 of runs 2 to 11, written to `stt-turns-before.json` in this folder. Pass: transcripts byte-identical to `baseline-transcripts.json`, and the harness median for 01-short within 10 percent of 1441 ms. | M4 | 3 | IDLE-05 |
| 2 | Persistent Kroko worker. `leko-voice --stt-worker` (a 2-line dispatch in `main.rs`; the same binary, no new install) runs new `dictation/worker_main.rs`: dlopen `~/lib/libsherpa-onnx-c-api.dylib` (override `LEKO_SHERPA_C_API`; its own `@loader_path` rpath finds `libonnxruntime.dylib`) through new `dictation/sherpa_ffi.rs`, create the recognizer once, print one ready line with the load time, then per request read length-prefixed 16-bit PCM on stdin (quantized exactly as the WAV writer does, so the worker sees the same samples as the one-shot path), create a fresh stream, decode, destroy the stream and write one JSON line. Keep 2 threads and greedy search in this step so output can match today exactly. New `dictation/persistent.rs` client: lazy spawn, one request at a time, the existing 15 s timeout, cancel kills the child, any start or decode failure falls back to `oneshot` for that turn with one log line, and `LEKO_STT_PERSISTENT=0` forces the one-shot path. `SherpaOnnxSttWorker::is_loaded` reports the child and `unload` kills it, then keeps the existing 1 MiB re-warm. No sherpa C header exists on this Mac and downloads are not allowed, so the `repr(C)` config is written from memory of the public `c-api.h`, placed in a zeroed 4 KiB buffer so unknown trailing fields read as defaults, and checked against the installed library: test `ffi_config_layout_matches_debug_print` sets `debug=1` and compares sherpa's printed config (tokens, encoder, decoder, joiner, num_threads, decoding_method) with what was set. Parity test `persistent_worker_matches_oneshot_transcripts`: the 3 s cut and all 3 fixtures give byte-identical text to the one-shot path. Expected warm 01-short: about 145 ms (decode 139 ms plus pipe cost; a guess until the step 1 harness measures it). | M4 | 1 | STT-03, STT-04, IDLE-01 |
| 3 | Idle gate and pre-spawn. Vendor `IdleGate` from `modules/rust/idle-worker` into new `dictation/idle_gate.rs` (std only). Today the UI loop unloads only Glide (`glide.maybe_unload_if_idle()`, `main.rs:274`). Add `stt.maybe_unload_if_idle()` beside it, using the same 300 s timeout; it skips while a request guard is held, and the STT `last_used` is stamped when every request ends, success or error (the Glide worker stamps only on success, `workers.rs:301`). On `ptt_start`, right after the mic opens (`main.rs:198`), call `stt.prespawn_on_ptt_start()` next to `glide.prespawn_on_ptt_start()` (`main.rs:207`), so the 1.2 s load runs while the user talks; a request that arrives before the ready line waits for it and never spawns a second worker. Tests: `stt_idle_unload_never_kills_inflight_decode` (mock worker sleeps 300 ms per request, idle timeout 50 ms) in `tests/ui_bridge_and_idle.rs`; `ptt_start_prespawns_stt_worker_once` (mock worker with a 300 ms ready delay, request sent at 50 ms, exactly one spawn) in `tests/worker_prespawn.rs`. Record the worker's physical footprint loaded and after idle kill, and the release-to-text time when the button is held 0.5, 1 and 2 s after a cold start. Transcripts stay byte-identical to step 2. | M4 | 1 | IDLE-03, IDLE-04, STT-05 |
| 4 | Set 4 threads in the worker config (card 6; the M4 has 4 performance cores). Measured with the CLI above: decode 0.139 to 0.101 s on 01-short, 0.557 to 0.466 s on 02-medium, 1.407 to 1.271 s on 03-long, WER unchanged. Beam 2 is not taken: it was slower on 01-short (0.159 s). Pass: normalized-word WER on each fixture is not above the step 2 value (0.0385, 0, 0); any text difference is printed. | M4 | 2 | STT-03 |
| 5 | Background chunking for long recordings, off by default (contract AC-012), on with `LEKO_STT_BACKGROUND=1`. Vendor `quiet_split` and `BackgroundDictation` from `modules/rust/quiet-chunk-dictation` into new `dictation/quiet_split.rs` and `dictation/background_dictation.rs`, with `min_pause_s` 0.25 (the crate default is 0.03), RMS at or below 0.01, part target 10 s (contract AC-002), and no split until 15 s of audio has arrived. `MicCapture` in `audio.rs` gets a sample feed (room freed by step 1) that never blocks the audio callback. Parts decode on the persistent worker while the user talks, each with a fresh stream; on release only the tail decodes. Join with spaces and normalize once after the join. If the parts' sample count differs from the recording, or any part fails, decode the whole recording once (contract AC-005). A cancel or a new turn drops stale parts (AC-006). With speaker isolation on for the turn, decode the whole turn as today, because parts would skip isolation (AC-009). Pass: 02-medium and 03-long normalized-word WER not above the whole-clip WER at the same settings; 01-short and the 3 s cut never split and stay byte-identical; release delay (close to text) median and p95 recorded for both modes (AC-011). Expected 03-long release delay: about 0.15 to 0.2 s vs about 1.3 s whole-clip (a guess from the decode rates above). | M4 | 2 | STT-01, STT-02, STT-04 |

Target after step 4: 01-short warm STT turn at most 200 ms (from 1441 ms), first turn after idle hidden behind the push-to-talk hold when the hold is longer than about 1.3 s (guess; step 3 measures it).

Parity here is end to end (M4): the transcript text from the persistent path against the one-shot path on the same audio, then WER against the fixture `.txt` files when a setting changes. A text model's logits do not apply to STT.

Contract and file notes:

- Plan-first is on. Every new code file needs an `ACTIVE.md` entry naming an open contract criterion. The open contract `kroko-background-dictation` covers this work: AC-010 (one worker, recognizer stays loaded during decoding, idle unload never interrupts) for steps 1 to 4, and AC-001, AC-002, AC-004, AC-005, AC-006, AC-011 and AC-012 for step 5. Its evidence lines still name Python tests under `tests/python/dictation/`, whose module is gone; changing that evidence is the user's call.
- New files: `voice_rs/src/dictation/` gets `mod.rs`, `oneshot.rs`, `sherpa_ffi.rs`, `worker_main.rs`, `persistent.rs`, `idle_gate.rs`, `quiet_split.rs`, `background_dictation.rs` (8, the limit), and `voice_rs/tests/` gets `stt_persistent_worker.rs` (8, the limit).
- Memory: while loaded, the worker child holds about 760 to 780 MB peak RSS on short clips, for up to 300 s after the last turn, then it is killed. `leko-voice --ui` itself still holds no model.
- Out of scope: AC-003 (150 ms re-hold grace), AC-007 and AC-008 (10-minute limit), the Python speaker-isolation spawn, the Parakeet retry path (its model folder does not exist), and the 1 MiB re-warm (IDLE-02; card 32 found no gain).

## Tests

Run from the repo root after every step.

- `cargo test --release -p leko-voice`
- `cargo test --release -p leko-voice --test guardrails`
- `cargo test --release -p leko-voice --test stt_persistent_worker -- --nocapture`
- `cargo test --release -p leko-voice --test worker_prespawn`
- `cargo test --release -p leko-voice --test ui_bridge_and_idle`
- `cargo test --release -p leko-voice --test turn_cancellation`
- `cargo test --release -p leko-voice --test stt_persistent_worker -- --ignored --nocapture stt_turn_speed_probe`
- `cargo build --release -p leko-voice --bin leko-voice`

## Rollback

All work stays on branch `opt/voice-stt`; `main` stays at `dc63376` until the user approves a merge. Before any rebuild of the live binary (`~/bin/leko-voice` links to `target/release/leko-voice`), copy it to `target/release/prod-leko-voice-dc63376`. Without a rebuild, `LEKO_STT_PERSISTENT=0` returns every turn to the one-shot `sherpa-onnx-offline` path, and background chunking stays off unless `LEKO_STT_BACKGROUND=1` is set. The running `leko-voice --ui` keeps its old binary until it restarts; the LaunchAgents are not touched.
