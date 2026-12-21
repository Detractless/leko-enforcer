# Speaker isolation: baseline and native Rust plan summary (2026-12-06)

Nothing is locked, no contract was created, no source file was edited, and the alkove source has not been fetched. The full plan is `OPT_PLAN.md` in this folder (`optctl plan-check`: ok). It is now 100 percent native Rust; the Python worker plan is withdrawn.

## 1. Merge of voice_rs steps 1 to 4

- `main` was fast-forwarded from `dc63376` to `607a854`. Step 5 (`6286fc1`) stays parked on `opt/voice-stt`.
- `.agent/plans/ACTIVE.md` and `.agent/features.json` lost their 2 entries for files that exist only in Step 5 (`dictation/quiet_split.rs`, `dictation/background_dictation.rs`). Those entries are saved word for word in `../voice_rs/step5-parked-plan-entries.md`, so they can go back if Step 5 merges. These 2 files are changed but not saved in git. The 16 older Python entries were already in git before this pass and were left alone.
- Tests on `main` (release build): 20 passed, 2 ignored. That covers `guardrails`, `stt_persistent_worker`, `worker_prespawn`, `ui_bridge_and_idle` and `turn_cancellation`.
- `target/release/leko-voice` was rebuilt (sha1 starts `e40cf9ae47dbde68`), and `~/bin/leko-voice` links to it. A smoke decode gave the same text as before.
- `prod-leko-voice-dc63376` was deleted. Leko is stopped (no launchd jobs, no processes). The contract `kroko-background-dictation` is still open and unchanged.
- Free disk: 7.2 GiB.

## 2. Measured baseline (main `607a854`, Apple M4, warm median / p95, 5 runs after 1 warm-up)

| Clip | Isolation wall | Python + model load | alkove compute | Peak footprint | Verdict |
|---|---|---|---|---|---|
| 3 s | 247.7 / 247.9 ms | 66.0 ms | 159.4 ms | 42.4 MiB | MATCH |
| 01-short (10.9 s) | 665.7 / 675.5 ms | 71.0 ms | 604.0 ms | 45.0 MiB | MATCH |
| 02-medium (39 s) | 2197.9 / 2231.4 ms | 73.6 ms | 2101.3 ms | 52.7 MiB | MATCH |
| 03-long (63 s) | 3482.6 / 3498.2 ms | 69.0 ms | 3726.7 ms | 57.0 MiB | REJECT |

The first two time columns come from different probes, so they do not add up exactly. The first column is the full Rust call; the others are from the Python phase marks.

- This is far over the 100 ms bar. On 01-short, isolation takes 7x as long as the warm STT step (94.0 ms).
- Python start, imports and model load are only about 70 ms per turn (about 10 percent). The real cost is alkove compute: 53 to 59 ms per second of speech, on one core, all of it after release.
- First spawn of a session: 741.1 ms. Max RSS: 62 to 87 MiB.
- Correction: the earlier line "a native Rust path is not possible" was wrong. alkove is pure Rust; the Python package is only a wrapper (section 3).

## 3. alkove v0.5.0 crates and dependencies (read with `gh api` GET only)

- Tag `v0.5.0` (not `0.5.0`) is commit `75ea3e1f25fe81ed82a3202529fc458cdea0813a`. Apache-2.0 with a `NOTICE` file; fine inside GPL-3.0-or-later `leko-voice`.
- `alkove-engine` (`crates/engine`): no dependencies at all; optional `fma` feature, off, stays off.
- `alkove-core` (`crates/core`): depends only on `alkove-engine`. `alkove-native` (`crates/native`): depends only on those two; used only to parse `voiceprint.json`.
- Total: zero third-party crates, about 641 KB of source. No BLAS, ONNX, C compiler step or network code. Rust 1.88 or newer (local 1.98.1).
- Core and native are not on crates.io, so the plan uses git dependencies pinned to the exact commit. The fetch happens once, at step 2, after you lock the plan.
- API: `Model::load(&[u8])`, `process(&Models, &[f32], ProcessOptions)`, streaming `Processor::new` / `push` / `end`, `Voiceprint::from_value`, and `fp::exact`, which the Python binding wraps around every call and the native worker will too.

## 4. Where the model files live

- Python cache (macOS may purge it): `~/Library/Caches/alkove/<sha256>/`.
- Copy for Leko, hashes checked: `~/Library/Application Support/Leko/models/alkove-0.5.0/` (4.3 MB). Files: `alkove-focus-1.alk` (2,320,032 bytes), `alkove-cue-1-preview.alk` (1,199,892), `alkove-timbre-1.alk` (970,064). All 3 match alkove's own manifest. The native worker reads only this folder.

## 5. Native plan summary (5 steps, branch `opt/voice-isolation`)

1. **Harness and move (M0).** Move today's Python code into `voice_rs/src/isolation/oneshot.rs` (kept only behind `LEKO_ISOLATION_NATIVE=0`). Add the speed probe, a gain log line, and a saved Python reference: hashes, exact RMS bits and verdicts for 4 clips and 2 voiceprints.
2. **Native worker (M0).** `leko-voice --isolation-worker` loads the 3 models once and calls alkove directly. Gate: same verdict and same SHA-256 as the Python reference on all 4 clips, plus a voiceprint reload. If not bit-identical: one retry with alkove-core at `opt-level = "s"`, then stop and ask (M1 tolerance). No talk-venv at run time. Expected about 607 ms on 01-short (guess).
3. **Idle unload and prespawn (M0).** `IdleGate`, 300 s, 0 MiB when idle; start the worker when push-to-talk starts. Hash check once per worker start.
4. **Stream during the hold (M0).** `push()` every 50 ms from `fed_offset = 0`, with backlog catch-up after a cold start; `end()` on release. Gain-1 turns only. Expected 15 to 25 ms on 01-short instead of 665.7 ms (guess).
5. **Quiet turns, gated (M4).** Isolate raw, then gain. Kept only if the 12-case verdict and WER gate passes.

## Before step 1 can start

The only open contract (`kroko-background-dictation`) does not cover isolation speed. New code files need a new contract, such as `speaker-isolation-worker`, created and opened by you. After that, `optctl lock` on this plan.
