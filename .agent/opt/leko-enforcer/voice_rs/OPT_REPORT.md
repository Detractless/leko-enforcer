# voice_rs STT optimization: results (branch `opt/voice-stt`, not merged)

Plan: `OPT_PLAN.md` (lock sha256 d0ebd92c8d773372..., unchanged). Commits on `opt/voice-stt` from `main` at `dc63376`:

| Step | Commit | What |
|---|---|---|
| 1 | 664d855 | One-shot path moved to `dictation/oneshot.rs`; speed harness added |
| 2 | 549890a | Persistent Kroko worker over the sherpa-onnx C API |
| 3 | 10dc84d | Prespawn on push-to-talk, idle unload |
| 4 | 607a854 | 4 worker threads |
| 5 | 6286fc1 | Background chunking for holds of 15 s or more (off by default; misses its WER bar, see 3) |

All raw numbers are JSON files in this folder.

## 1. Warm STT time per turn, before vs after (median / p95, ms)

`stt_turn_speed_probe`, 11 runs per clip, runs 2 to 11.

| Clip | Before (`stt-turns-before.json`) | After (`stt-turns-after.json`) | Median speedup |
|---|---|---|---|
| 3 s cut | 1296.0 / 1374.5 | 34.4 / 35.6 | 37.7x |
| 01-short (10.9 s) | 1463.1 / 1594.1 | 94.0 / 96.5 | 15.6x |
| 02-medium (39 s) | 1790.8 / 1937.2 | 376.6 / 406.9 | 4.8x |
| 03-long (63 s) | 2374.5 / 2589.5 | 736.4 / 773.6 | 3.2x |

Plan metric: baseline 1441 ms, after 94.0 ms, 15.33x (`opt-results.json`).

Run-to-run spread on 01-short warm median: 94.4 ms (plan-test run just before), 94.0 ms (optctl verify run), 110.9 ms (step 4 thread A/B, 20 runs), 161.9 ms (step 4 probe, CPU hot from back-to-back runs). The worst of these is still 8.9x faster.

## 2. Cold start: release-to-text after a push-to-talk hold (median of 3, ms)

`stt-cold-start-step3.json`, fresh client per run, transcribing the first hold seconds of 01-short.

| Hold | No prespawn | Prespawn at press |
|---|---|---|
| 0.5 s | 1623.5 | 879.2 |
| 1 s | 1388.7 | 651.1 |
| 2 s | 1425.6 | 62.9 |

A hold of about 1.3 s or more hides the model load completely.

## 3. Background chunking (step 5): release delay and WER

`stt-background-step5.json`. Both modes wait out the hold in real time, and background mode feeds 10 ms frames during it. 5 interleaved runs per mode. Release delay is release to text (median / p95, ms).

| Clip | Whole decode | Background | Parts | WER whole | WER background |
|---|---|---|---|---|---|
| 3 s cut | 57.2 / 62.4 | 58.6 / 63.5 | 0 | n/a | n/a (text identical) |
| 01-short | 126.0 / 143.0 | 115.1 / 117.7 | 0 | 0.0385 | 0.0385 (text identical) |
| 02-medium | 501.3 / 565.7 | 77.2 / 92.2 | 4 | 0 | **0.0100** |
| 03-long | 831.5 / 1006.8 | 124.6 / 130.5 | 6 | 0 | **0.0057** |

**The step fails its plan bar** ("02-medium and 03-long WER not above the whole-clip WER"). One word changes per long clip:
- 02-medium: "because you were sleeping" becomes "because you are sleeping" (part 1 of 4).
- 03-long: "head thrust forward" becomes "head thrushed forward" (last part).

Cause, measured with a scratch build (`stt-background-split-diag.json`): every split lands in a pause between sentences, and the changed words are not at a boundary. The same word changes when the parts are cut from the whole-gained audio, and also from raw audio with no gain at all, so the per-part quiet-speech gain is not the cause. The model simply decodes a few words differently when it hears shorter context. Fixing this needs a design change, such as overlapping parts, which means a new plan.

Other step 5 facts:
- Off unless `LEKO_STT_BACKGROUND=1`. It is also off whenever speaker isolation is on, and isolation is on for this user (voiceprint plus talk-venv exist). So live behavior is unchanged either way.
- Mock tests pass: holds under 15 s never split; releasing while a part is decoding joins all parts in order on one worker with one spawn; cancelling drops stale parts and reaps the worker within 1.5 s.
- If you press again while a background part is decoding, the worker is killed and reaped. The next turn may then cold-start; the prespawn on press hides most of that.

## 4. Worker memory

`stt-cold-start-step3.json`: the worker's physical footprint is 1498.8 MiB while loaded and 0 after the idle kill. The process is reaped, with no zombie. The plan guessed 760 to 780 MB of peak RSS, but the measured footprint is about 2x that. It is held for up to 300 s after the last turn. `leko-voice --ui` itself holds no model (idle under 20 MB, tested).

## 5. Parity, checks, judge, disk

- Transcripts are byte-identical to `baseline-transcripts.json` on all 4 clips after steps 1, 2, 4 and the final build. WER is 0.0385 / 0 / 0, the same as the baseline. The persistent worker matches the one-shot path byte for byte (`persistent_worker_matches_oneshot_transcripts`).
- The C-ABI layout check `ffi_config_layout_matches_debug_print` passes (debug=1; every set field matches, including `decoding_method`).
- All 8 plan tests pass, and `optctl verify` is clean: "lock: unchanged", 8 of 8 "test pass", "speed: 1441 -> 94 ms = 15.33x, faster".
- Not run: clippy, because it is not installed on this toolchain and downloads are not allowed.
- Live binary: `target/release/leko-voice` was restored to `prod-leko-voice-dc63376` (sha 0bd5f00c1581e378) after every build, test and probe. Leko is still stopped, as you asked.
- Free disk: 7.2 GiB.

### Blind judge (fresh AI agent, given only the `optctl digest` output; it is an AI and can be wrong)

Answer, unchanged:

> **Q1. Does the change match the locked plan?**
>
> Yes. The digest says "plan hash now: d0ebd92c…a327e" and "plan hash at lock: d0ebd92c…a327e", and it states "lock unchanged: yes". The two hashes are identical, so the plan was not edited after it was locked. The digest only lists the five steps and the tests as the plan. It doesn't show executed results, so the match rests on the hash alone.
>
> **Q2. Is the speed claim backed by the before/after numbers shown here?**
>
> No. The text gives "baseline: 1441 ms" and "after: 94 ms" with "ratio: 15.33x (faster)". The arithmetic is right (1441/94 ≈ 15.33). But the text has no measurement behind the "after" figure.
>
> - **No measurement:** The plan's own estimate for the warm 01-short turn is "about 145 ms ... a guess until the step 1 harness measures it". No harness output, `stt-turns-before.json` file or run list appears here.
> - **Below the plan's own guess:** The 94 ms is below even that estimate. Step 4 gives a decode time of "0.139 to 0.101 s on 01-short", so 94 ms is below the decode time alone.
> - **Unmatched metric:** The metric is defined as "spawn to transcript, warm median" on 01-short. The "after" number's source isn't stated, so it may not be that metric.
> - **No parity evidence:** No transcript or WER results are shown to confirm the output stayed the same.

What the digest leaves out:
- The 94 ms comes from `stt-turns-after.json` (the plan's own harness, runs 2 to 11). Section 1 of this report has it next to the before file.
- The 101 ms decode in step 4 was timed with the `sherpa-onnx-offline` CLI, not the persistent worker. Why the worker is a little faster is a guess: it skips the CLI's WAV read and setup work.
- The digest also does not show the step 5 WER miss. That miss is real, and it is covered in section 3.

## Code layout notes

No code file is over 350 lines. The largest are `tests/stt_persistent_worker.rs` at 346 and `src/ui_bridge.rs` at 342. `voice_rs/src/dictation/` and `voice_rs/tests/` are each at the 8-file limit. The `kroko-background-dictation` contract stays open, and its criteria were not changed.
