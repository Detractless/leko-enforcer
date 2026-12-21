# Contract: v11-voice-clarity-and-speaker-gate

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Push-to-talk turns reach Kroko clean and whole: the mic audio is resampled to 16 kHz without aliasing, the user's voice is split out by one warm alkove `Focus` that knows their voice sample, other voices are dropped by alkove's own `timbre::verify` gate, and opening consonants are no longer cut. The voice sample and voiceprint refresh themselves safely from the user's own accepted turns, so the gate keeps working as the mic, room and voice change.

## Domains
Domains: data
Verify-Timeout: 3600

## Acceptance criteria
- AC-001: The new 48 kHz to 16 kHz resampler (127-tap Blackman-windowed sinc, 7.5 kHz cutoff, unity DC gain, then every 3rd sample) passes a 1 kHz sine within 0.1 dB, and turns a 9 kHz sine into output at least 60 dB down with no 7 kHz alias.
  - evidence: voice_rs/tests/voice_clarity/resample_and_pad.rs "the resampler passes 1 kHz and removes the 9 kHz alias"
  - breaker: the nearest-sample pick stays in `audio.rs`, so a 9 kHz hiss folds down to 7 kHz inside the speech band.
- AC-002: Audio fed as cpal callbacks of 480, 441 and 1 samples gives output bit-identical to the same audio fed as one long block, because the 126-sample filter history and the decimation phase carry across callbacks.
  - evidence: voice_rs/tests/voice_clarity/resample_and_pad.rs "callback sizes do not change the resampled audio"
  - breaker: the phase restarts at 0 on every callback, so 441-sample blocks jitter the 16 kHz grid and click.
- AC-003: A device rate other than 48 kHz (44.1 kHz and 16 kHz are tested) is low-passed at its own rate and then linearly interpolated onto the 16 kHz grid, with output length within 1 sample of `len * 16000 / rate`.
  - evidence: voice_rs/tests/voice_clarity/resample_and_pad.rs "other device rates are filtered then interpolated to 16 kHz"
  - breaker: the code assumes a factor of 3 for every rate, so a 44.1 kHz headset plays back 9% fast to Kroko.
- AC-004: The audio Kroko decodes has exactly 4,000 zero samples (250 ms) before and after the turn, while the audio given to `Focus` and to `timbre` has no added samples.
  - evidence: voice_rs/tests/voice_clarity/resample_and_pad.rs "only the Kroko hand off is padded with 250 ms of silence"
  - breaker: the pad is added before isolation, so `Focus` and the gate hear 500 ms of extra silence and the score drops.
- AC-005: One `Focus` that is `reset()` before each turn gives output bit-identical to a fresh per-turn `Focus` built with the same print and sample, across 3 turns in the order user, other voice, user.
  - evidence: voice_rs/tests/voice_clarity/warm_focus.rs "a reset warm focus matches a fresh focus on every turn"
  - breaker: the worker keeps one `Chain` or skips `reset()`, so the other voice's turn bleeds into the next user turn.
- AC-006: The prime is the loudest 300 ms of the voice sample plus 64 ms of noise at 1e-4, cut to whole 256-sample hops, stepped after each `reset()`; its output never reaches the turn output, which is exactly as long as the turn input.
  - evidence: voice_rs/tests/voice_clarity/warm_focus.rs "the prime warms focus and never reaches the turn output"
  - breaker: the prime output is kept, so Kroko hears a 300 ms echo of the user's sample before every turn.
- AC-007: Turn audio pushed in uneven pieces (1,000, 37, 16,000 and 5 samples) gives the same output as one whole push: whole hops are stepped as they arrive, the rest carries to the next push, and at the end the 256-sample lag is flushed and dropped.
  - evidence: voice_rs/tests/voice_clarity/warm_focus.rs "uneven pushes and the lag flush give the same turn output"
  - breaker: the last partial hop is dropped at release, so the final word of every turn loses up to 16 ms.
- AC-008: When `voiceprint.json` or `voice_sample.wav` changes on disk, the worker rebuilds its `Focus` between turns, and the next turn uses the new print and sample without a restart; the rebuild is not counted in that turn's release time.
  - evidence: voice_rs/tests/voice_clarity/warm_focus.rs "a new print or sample is picked up between turns"
  - breaker: the worker reads the sample once at start, so a refreshed voice sample is ignored until the pill restarts.
- AC-009: The speaker gate calls `alkove_core::timbre::verify` at `Level::Lenient`; a rejected turn is dropped with no STT call, and every gated turn logs one line with the score, the verdict and the turn length.
  - evidence: voice_rs/tests/voice_clarity/speaker_gate.rs "the timbre gate drops other voices before STT and logs the score"
  - breaker: the old RMS-ratio `verdict::judge` still decides, so a loud TV voice passes as MATCH and reaches Kroko.
- AC-010: `timbre.min()` for the shipped `alkove-timbre-1.alk` is printed and is at most 12,032 samples (0.75 s); a turn shorter than it goes to STT with a "short" log line, per decision D2.
  - evidence: voice_rs/tests/voice_clarity/speaker_gate.rs "turns shorter than the timbre minimum follow the short turn rule"
  - breaker: `embed()` returns its too-short error and the turn is dropped, so a quick "Yes" is never heard.
- AC-011: The 640-sample `GATE_RMS` chunk zeroing and the `MIN_RMS` / `MIN_RATIO` MATCH test no longer change any audio, in the worker and in the `oneshot.rs` fallback; a turn whose first 40 ms is a quiet consonant (RMS 0.002) keeps those samples.
  - evidence: voice_rs/tests/voice_clarity/speaker_gate.rs "quiet opening consonants are no longer zeroed"
  - breaker: the zeroing stays in `oneshot.rs`, so turns on the fallback path still lose their first consonant.
- AC-012: The audio sent to Kroko is the `0.75 * split + 0.25 * input` blend at one single effective whole-turn quiet-speech gain `g` (any streaming pre-gain `g_pre` fed to `Focus` is reconciled by `g / g_pre` at release), clamped to ±0.98: an RMS 0.01 turn with gain 8 reaches Kroko at 8x effective scale, never 64x, and the gate verifies `g * input`.
  - evidence: voice_rs/tests/voice_clarity/speaker_gate.rs "the blend gets the quiet speech gain exactly once"
  - breaker: `normalize_quiet_speech` runs before the stream and `apply_gain` runs again after the blend, so quiet turns are boosted twice and clip.
- AC-013: On the lab's 104 turns (80 solo, 12 other voice only, 12 overlap), run through the product's capture, split, gate, blend, pad and Kroko path with a print built by the product's enrollment code from the lab's 3 print-b takes, at least 77/80 solo turns give the right text, 12/12 other-only turns are rejected or empty, and at least 5/12 overlap turns give the right text.
  - evidence: voice_rs/tests/voice_clarity/lab_bench.rs "the lab turns pass end to end through the product path"
  - breaker: the stream order (raw audio into `Focus`, gain after) behaves differently from the lab's gained input, and solo accuracy drops below the lab's.
- AC-014: In the same 104-turn run, the time from key release to the blended audio being ready has a median of at most 15 ms, and the per-turn split work has a median of at most 180 ms (today's per-turn Processor: 222 ms).
  - evidence: voice_rs/tests/voice_clarity/lab_bench.rs "release time and split work stay inside the lab budget"
  - breaker: the worker still builds a Processor and reads the sample on every turn, so each turn costs over 200 ms.
- AC-015: A turn enters the enrollment ring only if it passes `Lenient`, its split keeps at least 0.80 of the input RMS when `voice_sample.wav` is active (at least 0.55 when running with a print but no sample yet, and no split-ratio check when the turn passed unsplit on a fresh install), it is at least 1.5 s long with RMS at least 0.002, and its STT text is not empty or a lone filler; any one failure keeps it out.
  - evidence: voice_rs/tests/voice_clarity/enrollment.rs "only clean solo turns enter the enrollment ring"
  - breaker: the ring takes every turn, so a turn spoken over a TV voice becomes part of the user's print.
- AC-016: After 3 accepted turns give at least 3 s of speech (at most 1.5 s taken from any one turn), the worker writes `voice_sample.wav` (16 kHz, mono, 16-bit, exactly 48,000 samples, `Focus::set_sample` returns true) and `voiceprint.json` in today's wrapper (`{"source":"auto","count":N,"window":20,"voiceprint":...}`).
  - evidence: voice_rs/tests/voice_clarity/enrollment.rs "three accepted turns seed the voice sample and voiceprint"
  - breaker: the sample is written with fewer than 48,000 samples, so `set_sample` returns false and the split never uses it.
- AC-017: Every 20 accepted turns a candidate print is built; it replaces the current pair only if it verifies at `Balanced` against at least 2/3 of the last 20 accepted turns and the current print verifies the candidate sample at `Lenient`; a candidate built from another voice is refused and both files stay byte for byte the same.
  - evidence: voice_rs/tests/voice_clarity/enrollment.rs "a candidate print from another voice is refused"
  - breaker: the refresh promotes any candidate, so a voice that talks over the user for 20 turns takes over the print.
- AC-018: The sample and print are written atomically (temp file, then rename), and the pair they replace is kept as `voice_sample.wav.prev` and `voiceprint.json.prev`; a crash between the two writes leaves a readable pair.
  - evidence: voice_rs/tests/voice_clarity/enrollment.rs "the sample and print are replaced atomically with prev copies"
  - breaker: `fs::write` straight onto `voiceprint.json` is interrupted, the file is half written, and the gate fails open for every turn.
- AC-019: Before `voice_sample.wav` exists, turns run through `Focus` with the current print and no sample, gated at `Lenient` on that print; with no `voiceprint.json` at all, turns pass unsplit and ungated as today, and seeding follows decision D4.
  - evidence: voice_rs/tests/voice_clarity/enrollment.rs "first turns before a voice sample exists use the current print"
  - breaker: the worker refuses to start without a sample, so every turn after the update fails until the user re-enrolls by hand.
- AC-020: An empty, cut-off or wrong-model `voiceprint.json` or `voice_sample.wav` is logged with its path, treated as missing, and renamed to `*.bad` before seeding writes a new one; it is never silently overwritten.
  - evidence: voice_rs/tests/voice_clarity/enrollment.rs "a broken print or sample is reported and kept as bad"
  - breaker: a corrupt print makes `read_print` panic in the worker, so voice input dies until the file is deleted by hand.
- AC-021: The `voiceprint.json` written by the deleted Python rolling store (live file, `"source":"auto"`, `count` and `window` 20) still loads as the current print.
  - evidence: voice_rs/tests/voice_clarity/enrollment.rs "the voiceprint written by the old python store still loads"
  - breaker: the new reader expects a field the old file lacks, so every user upgrading loses their print.
- AC-022: Layout and repo rules hold: `check_structure.py` passes, no code file reaches 350 lines, `voice_rs/src/main.rs` does not grow, `voice_rs/src` keeps 8 files, `Cargo.lock` gains no package, the banned-words scan passes, no `.wav` is added to the repo, and no test writes outside a temp folder.
  - evidence: voice_rs/tests/voice_clarity/main.rs "layout lock file and repo rules hold for the voice clarity work"
  - breaker: a test enrolls into the real `~/Library/Application Support/Leko`, replacing the user's live voiceprint during `cargo test`.

## Checklist coverage
- DATA-1 -> criterion:AC-018
- DATA-2 -> criterion:AC-020
- DATA-3 -> criterion:AC-021

## Edge cases
- A one-word answer ("Yes", "Apps", "1 hour") of 0.4 to 1.3 s -> AC-010
- Another voice talks over the user (overlap) -> AC-013
- A TV voice speaks alone while the key is held -> AC-009
- The user's first turns after the update, before any voice sample exists -> AC-019
- A fresh install with no voiceprint at all -> AC-019
- The voiceprint or sample file is empty, cut off or from another model -> AC-020
- The pill crashes between writing the sample and the print -> AC-018
- Someone else uses the key for 20 turns -> AC-017
- A Bluetooth or 44.1 kHz mic -> AC-003
- A quiet speaker whose turn gets the full 8x gain -> AC-012
- A competitor at 0 dB, or one who speaks first ("So ..."), still leaks words in overlap -> out-of-scope: the split turns the other voice down but cannot remove it; the lab measured 6/12 overlap at best.

## Out of scope
- No change to the pill UI, the dialogue file, GLiDE or the daemon.
- No change to Kroko itself, its model, or the dictation (non push-to-talk) path beyond the shared 250 ms pad.
- No port of `timbre::verify` into the Python `oneshot.rs` fallback; it only loses its chunk zeroing.
- No upstream alkove change (`Chain::reset_focus`); the alkove revision stays at `9eeb44b`.
- No on-screen UI run, no change to live services, `~/bin/*` or `target/release` before merge, and no personal recording committed to the repo.

## Decisions
- D1 gain order: one whole-turn quiet-speech gain; raw turn audio streams into `Focus` during the hold, and the gain is applied once to the blend after release, while the gate verifies the gained turn | keeps the 2.7 ms release time of the streamed split, and AC-012 plus AC-013 prove it matches the lab; if raw-level streaming misses AC-013, `Focus` is fed a constant per-turn streaming pre-gain `g_pre` (from the rolling mic gain or the first active push), reconciled by `g / g_pre` at release, so AC-013 and AC-014 both still hold | REVERSIBLE
- D2 short turns: a turn shorter than `timbre.min()` goes to STT with a "short" log line (fail open), and every longer turn is gated | measured: every lab clip from 0.75 s up embedded fine and all 53 solo turns under 1.5 s passed `Lenient`, so only sub-minimum clips skip the gate | REVERSIBLE
- D3 first turns: until `voice_sample.wav` exists, `Focus` runs with the current print and no sample, gated at `Lenient` on that print, and switches to the new pair between turns with no restart | the live print still passes 90% of solo turns and rejects 11/12 other voices in the lab | REVERSIBLE
- D4 no print at all: turns pass unsplit and ungated as today, and seeding takes the first 3 turns that meet every other AC-015 rule without a speaker check | the live Mac already has a print, so this only affects a fresh install | REVERSIBLE
- D5 print source: `voiceprint.json` is embedded from all speech in the ring (3 to 6 s), while `voice_sample.wav` keeps exactly 48,000 samples | the lab's strong print b came from 4.65 s of speech; a print from only the 3 s sample is untested | REVERSIBLE
- D6 ring storage: the enrollment ring lives in worker memory only, so no voice audio is kept on disk except `voice_sample.wav` and its `.prev` | keeps recordings off disk; a restart only means seeding or refresh takes a few more turns | REVERSIBLE
- D7 enrollment trigger: after STT, the main process sends the worker one new message with the text verdict for the last turn, and the worker protocol version goes from 1 to 2 | the worker holds the turn audio, split ratio and timbre model; the text check lives in the main process | REVERSIBLE
- D8 lab clips: the bench and gate tests read the lab's clips and `warm-chain-results.json` in place from `LEKO_V11_LAB_DIR` (default `~/.t3/scratch/leko-stt-lab`) and fail, not skip, when they are missing | real voices with no recording copied into the repo | REVERSIBLE
- D9 new code folders, named after the feature for the plan gate: `voice_rs/src/voice_resample/`, `voice_rs/src/isolation/speaker_focus/`, `voice_rs/src/isolation/speaker_gate/`, `voice_rs/src/speaker_enrollment/`, the Kroko pad as a new file in `voice_rs/src/voice_resample/` (called from the existing `dictation/persistent.rs`, so no new file goes in `dictation/`), and tests in `voice_rs/tests/voice_clarity/` | `voice_rs/src`, `voice_rs/src/isolation` and `voice_rs/tests` are each at 8 files, the guardrails count only files, and every new folder shares a 4-letter prefix with "voice" or "speaker" for plan-gate rule R5 | REVERSIBLE
- D10 builds: every build and test runs with `CARGO_TARGET_DIR=target/v11`, `CARGO_BUILD_JOBS=2` and `CARGO_PROFILE_DEV_DEBUG=0`; the bench runs once in the closing verification | keeps the live `target/release` binaries that `~/bin/*` point at untouched | REVERSIBLE
- D11 bench bar: AC-013 and AC-014 sit one turn or a small time margin below the lab's best (78, 12, 6; 2.7 ms; 110 ms) | the lab numbers come from one run under load, and run-to-run noise is about one turn | REVERSIBLE
- D12 Python `oneshot.rs` fallback: it only loses the chunk zeroing and keeps its RMS MATCH check | porting `timbre` into the fallback is out of scope, and the warm worker is the default path | REVERSIBLE
