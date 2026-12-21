# V11 voice clarity and speaker gate: decisions to sign off

Contract: [v11-voice-clarity-and-speaker-gate.md](v11-voice-clarity-and-speaker-gate.md) (22 criteria, draft, not opened).
Each line has one recommended answer. Approve all, or name the ones to change.

## What the probe found (read only)
- **Gain flow:**
  - The lab gains the turn once: clean resample, then gain, then `Focus`, then blend with the gained input, then pad, with no gain after.
  - Today's product also gains once. The batch path gains before isolation (`replies.rs:291`). The stream path sends raw audio and gains after the split (`worker_main.rs:164`, `apply_gain` at `:176`).
  - Following handoff A3 and B4 literally (gain before, `apply_gain` after the blend) would boost quiet turns twice. Decision D1 fixes this and AC-012 tests it.
- **Short turns:** `timbre.min()` was never printed in the lab. Every clip from 0.75 s up (12,032 samples) embedded fine, so the minimum is at most 0.75 s.
  - All 53 solo turns under 1.5 s passed `Lenient`, including "yes", "no", "cancel" and "app" (scores 0.417 to 0.633).
  - Below the minimum, `embed()` returns an error. It does not pad.
  - "~1.5 s" is the old enrollment rule, not the gate's limit.
- **First 3 turns:** handoff section C says to seed from the next 3 accepted turns, gated on the live print, but it does not say how turns run before the sample exists. Decision D3 fills that gap.
  - The live print (`voiceprint.json`, Nov 29) passes 90% of solo turns and rejects 11/12 other voices at `Lenient`.
- **Caps:**
  - `voice_rs/src`, `voice_rs/src/isolation` and `voice_rs/tests` each hold 8 files. A guardrail test pins `voice_rs/src` at exactly 8, but subfolders are allowed.
  - `main.rs` is at 348 lines and may not grow.
  - `worker_main.rs` (313 lines) and `worker_client.rs` (314) have about 35 lines of room each, so new logic goes in new subfolders.
- **Lab and live state:**
  - Nothing is listening on port 8770, and no lab worker is running.
  - The one `--isolation-worker` process belongs to the live pill (parent PID 92150).
- **Handoff gaps:**
  - The enrollment rules (0.8 split ratio, 20-turn refresh, 2/3 promote rule, `.prev` files) were proposed but never measured.
  - The lab's print came from 4.65 s of speech, not a 3 s sample.
  - Phase carry across callbacks in the resampler was never tested in the lab.
  - The prime was cut from a different take, not from the sample.

## Decisions (recommended answer first)
- **D1. Gain order:** one whole-turn gain. Raw audio streams into `Focus` while the key is held, the gain is applied once to the blend after release, and the gate checks the gained turn. This keeps the 2.7 ms release time. If raw-level streaming misses the 104-turn bench (AC-013), `Focus` gets a constant per-turn pre-gain `g_pre` (from the rolling mic gain or the first active push), and the blend is scaled by `g / g_pre` at release, so the single effective gain `g` (AC-012) and the 15 ms release bar (AC-014) both still hold.
- **D2. Short turns:** a turn shorter than `timbre.min()` goes to STT with a "short" log line. Every longer turn is gated. This affects only sub-0.75 s clips.
- **D3. Before a voice sample exists:** `Focus` runs with the current print and no sample, gated at `Lenient` on that print. The worker switches to the new sample and print between turns, with no restart.
- **D4. No print at all (fresh install):** turns pass unsplit and ungated, as today. Seeding takes the first 3 qualifying turns without a speaker check.
- **D5. Print source:** the print is built from all collected speech (3 to 6 s, close to the lab's 4.65 s). `voice_sample.wav` stays at exactly 48,000 samples.
- **D6. Ring storage:** recent turn audio stays in memory only. The only voice audio on disk is `voice_sample.wav` and its `.prev`.
- **D7. Enrollment trigger:** after STT, the main process tells the worker whether the last turn's text was real. The worker protocol goes from version 1 to 2.
- **D8. Test audio:** the bench and gate tests read lab clips in place from `LEKO_V11_LAB_DIR` (default `~/.t3/scratch/leko-stt-lab`). If the clips are missing, the tests fail rather than skip. No `.wav` is copied into the repo.
- **D9. Folders:**
  - New code: `voice_resample/`, `isolation/speaker_focus/`, `isolation/speaker_gate/`, `speaker_enrollment/`.
  - The Kroko pad is a new file in `voice_resample/`; the existing `dictation/persistent.rs` calls it, so no new file goes in `dictation/`.
  - Tests go in `tests/voice_clarity/`.
  - These names pass the plan gate's folder rule.
- **D10. Builds:** use `CARGO_TARGET_DIR=target/v11`, `CARGO_BUILD_JOBS=2` and `CARGO_PROFILE_DEV_DEBUG=0`.
  - Make no on-screen runs, and leave `~/bin/*` and `target/release` alone.
  - The bench runs once, at closing.
- **D11. Bench bar (AC-013, AC-014):**
  - At least 77/80 solo turns give the right text, 12/12 other-only turns are rejected, and at least 5/12 overlap turns give the right text.
  - Release time median is at most 15 ms, and the split work median is at most 180 ms.
  - Each bar is 1 turn or a little time below the lab's best (78, 12, 6; 2.7 ms; 110 ms), to allow for normal run-to-run noise.
- **Enrollment split ratio (AC-015):** at least 0.80 once `voice_sample.wav` is active, at least 0.55 with a print but no sample yet (cold ratios were 0.6 to 0.93), and no ratio check for unsplit turns on a fresh install.
- **D12. Python `oneshot.rs` fallback:** it loses only the chunk zeroing. It keeps its RMS MATCH check, because porting `timbre` to it is out of scope.

## Risks
- The gate numbers come from 80 takes in one session. Check the logged scores on real sessions before trusting the margin.
- Overlap stays weak: the lab's best was 6/12.
- If `Focus` is not level-independent, D1's stream order can miss AC-013. The fallback in D1 covers that case.
