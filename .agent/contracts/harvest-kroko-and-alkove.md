# Contract: harvest-kroko-and-alkove

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Dictation in `voice_rs` runs on the pure Rust `msi-kroko-stt` crate (rev `218e57a`) instead of the `sherpa-onnx` library loaded at run time, the speech model unloads after 15 idle seconds instead of 300, and `alkove` comes from the Speed Lab fork (`Detractless/alkove` at `9eeb44b`, `fma` on). Transcripts stay byte for byte the same, the quiet-turn gate stays 12 of 12, and Bluetooth audio and the turn watchdog behave as today.

## Domains
Domains: none
Verify-Timeout: 1800

## Acceptance criteria
### Kroko swap
- AC-001: `voice_rs/Cargo.toml` depends on `msi-kroko-stt` from `https://github.com/Detractless/msi-kroko-stt` at rev `218e57a48661bc826d8b972b6a22ad61b6024da5`, and no sherpa code is left: `sherpa_ffi.rs` and `oneshot.rs` are gone, no file under `voice_rs/src/` names `sherpa`, `LEKO_SHERPA_C_API` or `sherpa-onnx-offline`, and `.github/workflows/dictation-benchmark.yml` no longer installs sherpa-onnx.
  - evidence: voice_rs/tests/kroko_harvest/main.rs "sherpa is gone and kroko is pinned"
  - breaker: A sherpa fallback or a dead `dlopen` path is left behind, or the crate floats on a branch instead of the pinned rev.
- AC-002: For the 3 corpus clips in `tests/fixtures/dictation-corpus/` (short, medium, long) the Kroko transcript text is byte-identical to the sherpa transcripts recorded in `.agent/opt/leko-enforcer/voice_rs/baseline-transcripts.json`, copied into a tracked fixture before the swap.
  - evidence: voice_rs/tests/kroko_harvest/parity.rs "kroko matches the recorded sherpa transcripts byte for byte"
  - breaker: Text drifts (a word, a capital, a space, punctuation) after the swap, so dictation output changes.
- AC-003: The persistent worker still serves turn after turn without reloading, a cancel or kill stops the decode, and no child process is left behind.
  - evidence: voice_rs/tests/stt_persistent_worker.rs "worker_children_are_reaped_after_cancel_and_kill"
  - breaker: The new in-process decoder ignores cancel or the worker leaks children after a stop.
- AC-004: A decode still gives up after 15 seconds and returns a plain timeout error; a cancel during decode returns control within 1 second.
  - evidence: voice_rs/tests/kroko_harvest/main.rs "a stuck decode times out and a cancel returns quickly"
  - breaker: The old 15 second guard is lost with `oneshot.rs`, so a stuck decode hangs the turn.
- AC-005: A missing, cut short or corrupt `.krokom` file gives one plain error naming the file and the setting `LEKO_KROKO_MODEL_DIR`; dictation reports the failure, the daemon keeps running, and the model file is never written.
  - evidence: voice_rs/tests/kroko_harvest/main.rs "a missing or broken krokom file gives a plain error and writes nothing"
  - breaker: A bad model file panics the worker or is overwritten by a half load.
### Idle timeout
- AC-006: The speech model unloads after 15 idle seconds by default; `LEKO_STT_IDLE_UNLOAD_SECONDS` still overrides it; the isolation worker keeps its 300 second default under its own setting `LEKO_ISOLATION_IDLE_UNLOAD_SECONDS`.
  - evidence: voice_rs/tests/kroko_harvest/idle.rs "speech unloads after fifteen idle seconds and isolation keeps three hundred"
  - breaker: The shared timeout is cut to 15 for both, so the isolation worker reloads on every turn.
- AC-007: An unload never cuts off a decode that is running.
  - evidence: voice_rs/tests/kroko_harvest/idle.rs "an idle unload never stops a running decode"
  - breaker: The 15 second timer fires during a long clip and drops the transcript.
### Alkove
- AC-008: `alkove-core`, `alkove-engine` (with `features = ["fma"]`) and `alkove-native` come from `https://github.com/Detractless/alkove` at rev `9eeb44b19178733df361af5f0e3f9e052dcc8137`, and the pin test checks that rev and feature tree.
  - evidence: voice_rs/tests/isolation_worker/main.rs "alkove_dependency_is_pinned_and_minimal"
  - breaker: The old `alkove-ai` rev stays in `Cargo.lock`, or `fma` is missing, or the pin test still names the old rev.
- AC-009: The quiet-turn gate passes 12 of 12 (4 clips at 3 scales, word error no worse than today) when run with `--ignored`.
  - evidence: voice_rs/tests/isolation_worker/streaming.rs "gain_first_gate"
  - breaker: The fork's `fma` math moves isolation enough to let a quiet voice through or drop the user's words.
- AC-010: With the fork, native isolation gives the same MATCH or NO MATCH verdict as `python_reference.json` for every clip and voiceprint, including after a voiceprint reload, and every sample of the isolated f32 output differs from the old-rev output by at most 6e-5 (the owner-approved `fma` drift is 2.1e-5 short, 5.34e-5 long state). The old-rev output is recorded before the swap; the exact SHA-256 checks in `parity.rs` become this verdict plus tolerance check.
  - evidence: voice_rs/tests/isolation_worker/parity.rs "native_isolation_stays_within_the_approved_fma_tolerance"
  - breaker: The fork flips a verdict or moves isolated audio by more than 6e-5, or the old exact SHA check fails on the approved drift and is deleted instead of replaced.
### Keep what works
- AC-011: A panicking or silent turn still returns the pill to idle.
  - evidence: voice_rs/tests/turn_watchdog/main.rs "a_panicking_or_silent_turn_returns_the_pill_to_idle"
  - breaker: The new decoder blocks the turn thread so the watchdog never fires.
- AC-012: Every Bluetooth output test still passes and the protected paths and layout rules hold.
  - evidence: voice_rs/tests/guardrails.rs "bluetooth_output_keeps_protected_paths_and_layout_rules"
  - breaker: The swap changes audio routing or touches protected files.
- AC-013: Every code file this contract adds or changes has at most 350 lines, snake_case names for new Rust files, at most 8 code files per folder (new files go under `voice_rs/src/dictation/`, never loose in `voice_rs/src/`), and no em or en dash; no `.krokom`, `.onnx` or `.wav` model file is tracked.
  - evidence: voice_rs/tests/kroko_harvest/main.rs "kroko files keep the layout rules and no model is tracked"
  - breaker: A ninth file lands in `voice_rs/src/`, `persistent.rs` (338 lines) grows past 350, or a model file is committed.

## Derived checklist
- D-1: the pinned crate and the removed sherpa code -> criterion:AC-001
- D-2: transcripts byte for byte -> criterion:AC-002
- D-3: cancel, kill and child cleanup -> criterion:AC-003
- D-4: the 15 second decode timeout -> criterion:AC-004
- D-5: a bad model file is reported and never written -> criterion:AC-005
- D-6: the split idle timeouts -> criterion:AC-006
- D-7: the alkove fork pin -> criterion:AC-008
- D-8: the 12 of 12 quiet-turn gate -> criterion:AC-009
- D-9: watchdog and Bluetooth unchanged -> criterion:AC-011

## Edge cases
- An empty or all-silent clip gives an empty transcript, not an error -> AC-002
- The `.krokom` file is missing on first run -> AC-005
- The idle timer fires during a long decode -> AC-007
- `LEKO_STT_IDLE_UNLOAD_SECONDS` set to 0 or text -> AC-006
- Streaming, voice activity detection or hotwords -> out-of-scope: today's dictation is batch only

## Out of scope
- Any speed or memory target; the Speed Lab owns model speed and memory, so no criterion gates on time or RAM.
- The open `kroko-background-dictation` contract and its Python-era criteria; it stays as it is.
- Removing the old ONNX model folder `kroko-asr-xl-en-offline/` from disk; a later step the user approves.
- Changes inside `~/Projects/msi-kroko-stt` or `~/Projects/alkove-speed-lab`.

## Decisions
- Pin the alkove fork URL `https://github.com/Detractless/alkove` at `9eeb44b` | the fork is saved online and the handoff names it | REVERSIBLE
- Split the idle timeout: speech 15 s, isolation keeps 300 s under its own setting | isolation reload is not 2.6 ms, so cutting it would slow every turn | REVERSIBLE
- Remove sherpa fully, with no fallback | it is broken on Unix and two engines double the test work | REVERSIBLE
- Pack `kroko-asr-xl-en.krokom` once with the packer in `~/Projects/msi-kroko-stt` (read only use), writing into the Leko model folder | the repo is not edited and the user approves the one run | REVERSIBLE
- New code goes under `voice_rs/src/dictation/` | `voice_rs/src/` already has 8 code files | REVERSIBLE
