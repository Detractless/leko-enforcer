# Contract: native-leko-rust-voice

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Replace Python `voice/` and `talk-venv` with a native Rust `leko-voice` crate (`voice-rs/` or `voice_core/`) running Option B (~8-15 MB idle RAM, `cpal` audio, `leko-audio` AEC, `leko-pill` JSON UI bridge, `leko-core` direct execution, `block-handoff.json` watcher with RMS waveform levels, exits-when-idle `leko-glide` pre-spawned on pill press, on-demand Kroko/Parakeet STT, and calm Maeve non-action replies), and update `com.leko.pill` in `cli/` to launch the native binary.

## Domains
Domains: cli, data

## Acceptance criteria
- AC-001: `leko-voice` runs the Option B idle-RAM host (~8-15 MB idle physical footprint, dropping `TurnDetector` dead weight) with `leko-pill` stdin/stdout JSON events (`state`, `thinking`, `speaking`, `draft`, `reply_card`, `audio_level`, `reset`, `card_dismiss`), `block-handoff.json` 0.2s polling, and 40ms-window TTS RMS waveform levels.
  - evidence: voice_rs/tests/ui_bridge_and_idle.rs "ui_bridge_events_handoff_and_idle_footprint_match_contract"
  - breaker: `leko-voice` loads `TurnDetector` or `libonnxruntime` in-process, breaks `leko-pill` JSON protocol, or exceeds 20 MB idle RAM.
- AC-002: Pressing the pill (`ptt_start`) pre-spawns `glide-eval-cli` in the background while the user is still speaking (0 ms perceived wake-up delay), and `GlideWorker` + `SttBackend` exit/unload after configurable idle timeout with 1 MiB sequential OS page-cache pre-warming on startup and after exit.
  - evidence: voice_rs/tests/worker_prespawn.rs "ptt_start_prespawns_glide_and_idle_unloads_with_prewarm"
  - breaker: `glide-eval-cli` stays resident at idle or spawns sequentially only after `ptt_end`.
- AC-003: `leko-voice` implements the full Pass K router (via `leko-glide`), `TurnContext` (45-60s in-RAM TTL, zero disk transcripts), `DraftBuilder` (using `spoken_to_written` ITN and `leko-core` direct execution), Selective Verification (Styles A, B, C), and atomic `decision_log.jsonl` append.
  - evidence: voice_rs/tests/turn_context_and_pass_k.rs "pass_k_turn_context_draft_and_verification_hold"
  - breaker: a mid-draft glossary question drops draft state, verification repeats a style, or Pass K routing drifts.
- AC-004: Maeve's calm non-action replies are wired directly to speech (`"I'm here. What do you need?"`, `"Anytime. Let me know if you need anything else."`, `"I can't do that yet. I can help with blocking rules, schedules, timers, and passes."`, `"I didn't quite catch that. Try again whenever you're ready."` after 1 Parakeet retry, `"Got it. No changes made."`, silent `weak_moment_abort`, `ask_capability`, `explain_term` preserving draft, and calm `coaching_or_venting`).
  - evidence: voice_rs/tests/maeve_replies.rs "calm_maeve_non_action_replies_and_parakeet_retry_hold"
  - breaker: gibberish loops Parakeet retry, `weak_moment_abort` speaks a prompt, or non-action turns stay silent.
- AC-005: `cli/` updates `com.leko.pill` LaunchAgent generation and binary installer to run native `leko-voice` (`--ui`) and `leko-pill` with zero Python venv dependency.
  - evidence: cli/tests/daily_driver_launch_agents.rs "pill_plist_targets_native_leko_voice_binary"
  - breaker: `leko agent install` still writes a `talk-venv/bin/python3 -m voice.session.runtime` LaunchAgent.
- AC-006: `leko-voice` CLI flags (`--ui`, `--help`) and headless unit/integration tests run with mock audio, mock STT, mock TTS, and mock GLiDE worker with zero model weights, zero mic/speaker access, and zero live LaunchAgent touches.
  - evidence: voice_rs/tests/cli_and_headless.rs "voice_cli_and_headless_suite_run_without_weights_or_audio_hw"
  - breaker: `cargo test -p leko-voice` fails in offline CI or opens audio hardware.
- AC-007: Protected paths (`src/blocker-extension/`, `src/page-regions/regions.mjs`, `enforcers/`) remain byte-identical to `main`, live LaunchAgents and port 8765 are untouched during tests, every new or touched file is under 350 lines, every touched directory has at most 8 immediate entries, zero em-dashes exist anywhere, and `shadow_mode: false` and non-overridable `nsfw` invariants hold.
  - evidence: voice_rs/tests/guardrails.rs "voice_protected_paths_and_structure_limits_hold"
  - breaker: a protected file changes, a file exceeds 349 lines, or an em-dash or policy bypass is introduced.

## Checklist coverage
- CLI-1: Wrong or missing arguments to `leko-voice` print usage to stderr and exit non-zero -> criterion:AC-006
- CLI-2: `leko-voice` writes startup/status JSON to stdout, errors to stderr, and sets exit code -> criterion:AC-006
- CLI-3: Running `leko-voice --help` or handling empty `decision_log.jsonl` is safe -> criterion:AC-006
- DATA-1: `decision_log.jsonl` appends atomically so crashes never corrupt prior lines -> criterion:AC-003
- DATA-2: Missing or corrupt `decision_log.jsonl` or `block-handoff.json` is reported plainly and never overwritten -> criterion:AC-001
- DATA-3: `block-handoff.json` `"version": 1` schema remains compatible -> criterion:AC-001

## Edge cases
- Empty audio capture or `ptt_cancel` mid-utterance -> criterion:AC-002
- Parakeet 2nd-pass retry returns garbled text or missing Parakeet weights -> criterion:AC-004
- `TurnContext` expires after 45-60s TTL mid-session -> criterion:AC-003
- `block-handoff.json` missing or malformed -> criterion:AC-001
- Audio hardware unavailable in headless CI -> out-of-scope: CI uses mock audio/STT/TTS backends

## Out of scope
- Editing `src/blocker-extension/`, `src/page-regions/regions.mjs`, or `enforcers/`.
- Porting `TurnDetector` (`turn-1-mini.step.int8dyn.onnx`) dead weight.
- Deleting Python `voice/` or `src/daemon/` before live cutover verification.

## Decisions
- Use trait-abstracted exits-when-idle `TtsBackend` (on-demand `ptts` / native TTS worker) and optional/skippable `alkove` hook | `ptts` and `alkove` have no public crates.io Rust crates and `alkove` is already optional | REVERSIBLE
- Use trait-abstracted `SttBackend` (`sherpa-onnx` Kroko default + Parakeet 2nd-pass retry) with idle unload and 1 MiB page-cache pre-warm | keeps idle RAM ~8-15 MB while preserving 2nd-pass accuracy | REVERSIBLE
- Pre-spawn `glide-eval-cli` on `ptt_start` while the user is still speaking | hides cold-load latency for 0 ms perceived delay | REVERSIBLE
- Keep Python `voice/` intact during this contract and retire it after live `com.leko.pill` cutover | preserves instant rollback on `main` | REVERSIBLE
