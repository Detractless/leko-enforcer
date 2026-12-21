# Contract: seal-gaps-and-ui-tests

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.

## Goal
A rule's seal holds no matter how a change arrives: `edit-rule`, `queue-edit` and `delete-rule` work out the direction from the real change (a claimed "tighten" can no longer switch off or loosen a sealed rule), and every voice rule change goes through core's `allow_edit`. The 7 old `tests/ui` failures are fixed by checking today's Rust and pill code (no check is dropped), so the full `tests/ui` suite passes with 0 failures.

## Domains
Domains: cli, data, ui

## Acceptance criteria
- AC-001: Core works out a change's direction by comparing the rule before and after, fail-closed: it is Tighten only when every changed part is on a short allow-list (turning the rule on, renaming it, adding a penalty where there was none, a stricter pass cap with the rest of the pass unchanged, adding a seal to an unsealed rule); turning the rule off is Pause; every other change (seal removed, replaced or shortened, target, schedule, pass requirement or length, penalty changed or removed, id, created_at) is Weaken, and updated_at is ignored.
  - evidence: core/tests/native_seals.rs "change_direction_is_tighten_only_for_strictly_stricter_changes"
  - breaker: a change to the seal, target, schedule or pass requirement is called Tighten, as today's unused `direction_of` does by default.
- AC-002: `edit-rule`, `queue-edit` and `delete-rule` take no `--direction` flag: given one with any value, they print a usage line on stderr, exit 2 and leave the rules file byte for byte unchanged.
  - evidence: cli/tests/rule_edit.rs "edit_commands_refuse_a_direction_flag_and_change_nothing"
  - breaker: `--direction tighten` is still read, or silently ignored while the edit goes ahead.
- AC-003: On a rule whose countdown seal is not yet due, an `edit-rule` or `queue-edit` that weakens any field (enabled, seal, pass, target, schedule, penalty) exits 1 with "The seal blocks this change." on stderr and leaves the file byte for byte unchanged, also when run a second time; under a queued delay seal the same edit is queued, not applied.
  - evidence: cli/tests/rule_edit.rs "a_disguised_weakening_of_a_sealed_rule_never_lands"
  - breaker: one field slips through, for example `--field seal` with an unsealed value or `--field enabled --value false` lands at once.
- AC-004: Real tightening still lands at once on a sealed rule with no `--direction` flag (turning it on, renaming it, adding a penalty, a lower pass cap, sealing an unsealed rule), and running the same edit twice is safe and leaves the same rule.
  - evidence: cli/tests/rule_edit.rs "a_tightening_edit_lands_immediately"
  - breaker: the fail-closed check overcorrects and makes honest tightening wait for the seal.
- AC-005: Voice "turn off" or "disable" of a rule goes through `allow_edit` as a Pause: a blocking seal leaves the rule on and the reply says the seal blocks it, a queued delay seal gets a pending edit, an unsealed rule turns off; "turn on" or "enable" lands at once; a command that names no known rule changes nothing.
  - evidence: voice_rs/tests/turn_context_and_pass_k.rs "voice_turning_a_rule_off_obeys_its_seal"
  - breaker: voice still sets `enabled = false` on a sealed rule, or falls back to the first rule in the file.
- AC-006: Voice "seal", "delete" and "pass" never get around a seal: "seal" only seals an unsealed rule and never replaces an existing seal; "delete" with no site named removes nothing and a sealed delete obeys `allow_edit`; "pass" is recorded only through core's pass functions for the named rule, at the real time, and only when core says its requirement is met (never for NoPass); "credit" does not trigger "edit"; a corrupt rules file is reported in the reply and never overwritten.
  - evidence: voice_rs/tests/turn_context_and_pass_k.rs "voice_seal_delete_and_pass_never_get_around_a_seal"
  - breaker: "delete" with no site wipes every unsealed rule, "seal" swaps a long seal for a 5 minute one, or "pass" writes the fixed 2026-12-02 time.
- AC-007: A blocked-page handoff from the daemon is spoken: voice reads the daemon's `speech` field first, then falls back to `text`, `message` and `reply`.
  - evidence: voice_rs/tests/ui_bridge_and_idle.rs "a_block_handoff_speaks_the_daemon_speech_field"
  - breaker: voice keeps reading only `text`, `message` and `reply`, so a blocked page stays silent.
- AC-008: The block handoff UI test checks the Rust voice code instead of the deleted Python file: it fails if voice stops reading `speech`, and keeps its existing card checks.
  - evidence: tests/ui/pill-block-handoff.test.mjs "v2 status produces one spoken reply card"
  - breaker: the test still reads voice/session/runtime.py, or its speech check is deleted.
- AC-009: The yellow preview card stays hidden until the pill has grown to card size (at least 300 by 200) and one frame has run, then shows; the test drives the window size and the frame instead of expecting an instant reveal.
  - evidence: tests/ui/test-pill-timings.mjs "yellow_transcript_preview_and_simultaneous_reveal_flow"
  - breaker: the card shows before the window grows (the flash fixed in #93 and #95), or never shows.
- AC-010: Voice launches `leko-pill`, never the old `leko-ui`, and handles `ptt_start` and `ptt_end`; the test reads voice_rs/src/main.rs and voice_rs/src/ui_bridge.rs instead of the deleted Python files.
  - evidence: tests/ui/test-pill-bridge.mjs "legacy_ui_and_voice_events_are_absent"
  - breaker: a `leko-ui` launch comes back, or the test still opens voice/core/ui_bridge.py.
- AC-011: A hold of 200 ms or less posts `ptt_cancel`, a longer hold posts `ptt_end`, a click still posts its action, and voice handles `ptt_cancel`.
  - evidence: tests/ui/test-pill-input.mjs "hold_and_click_still_emit_the_same_actions"
  - breaker: a short tap sends `ptt_end` (noise reaches speech to text), or a long hold is thrown away as a cancel.
- AC-012: Every touched core and cli file stays under 350 lines, no core or cli folder goes over 8 entries, and the protected browser paths keep their hash.
  - evidence: cli/tests/guardrails.rs "shape_limits_protected_paths_and_fixed_flags_hold"
  - breaker: a ninth file lands in core/src/domain or cli/tests, or a protected path changes.
- AC-013: Every touched voice file stays under 350 lines and no voice folder goes over 8 files.
  - evidence: voice_rs/tests/guardrails.rs "voice_protected_paths_and_structure_limits_hold"
  - breaker: turn_context.rs grows past 350 lines, or a ninth file lands in voice_rs/src or voice_rs/tests.

## Checklist coverage
- CLI-1 -> criterion:AC-002
- CLI-2 -> criterion:AC-003
- CLI-3 -> criterion:AC-003
- DATA-1 -> criterion:AC-003
- DATA-2 -> criterion:AC-006
- DATA-3 -> out-of-scope: the rules file format does not change; no field is added, removed or renamed.
- UI-1 -> out-of-scope: no screen is added; the only new messages are voice replies, covered by AC-005 and AC-006.
- UI-2 -> criterion:AC-011
- UI-3 -> criterion:AC-009

## Edge cases
- `--direction tighten` (or any valid value) passed to edit-rule, queue-edit or delete-rule -> AC-002
- `--field seal` with a new seal that looks stricter but drops the countdown -> AC-001
- `--field id` or `--field created_at` on a sealed rule -> AC-001
- An edit that sets a field to the value it already has -> AC-004
- A bad JSON value or an unknown field half way through an edit -> AC-003
- Voice "disable" or "delete" with no site named -> AC-005
- "credit" or "edited" inside a voice sentence -> AC-006
- A corrupt rules.json during a voice change -> AC-006
- A handoff that carries both `speech` and `text` -> AC-007
- A tap of exactly 200 ms -> AC-011
- Typing, task, password or verifier seals unlocked with the self-claimed `--proof-*` flags -> out-of-scope: needs a real proof flow; see Out of scope.
- Tests running 2 or 3 times (two symlinked test files, three files importing test-pill-timings.mjs) -> out-of-scope: they pass on every run.

## Out of scope
- The self-claimed `--proof-typing`, `--proof-task`, `--proof-password` and `--proof-verifier` flags, which unlock those seals from the CLI. Removing them without a real proof flow would lock those seals for good; they need their own contract.
- `request-pass --pass` and `--elapsed-seconds`, which let the CLI caller set the pass or claim credit.
- The duplicate test runs from the symlinks and the timings import.
- `ui/src/state.rs` not mapping `ptt_cancel` (looks harmless, not confirmed).
- Voice "create" stays as it is (a new rule only adds limits).
- Any pill layout, color, timing or daemon change.

## Decisions
- Core owns one fail-closed `direction_of(old, new)` in edit_gate.rs, and cli and voice both call it before `allow_edit` | one place decides what counts as tightening | REVERSIBLE
- `--direction` is refused with exit 2 on edit-rule, queue-edit and delete-rule, as toggle-custom-rule already does | a flag the caller picks can never be trusted for a seal | REVERSIBLE
- Fail-closed allow-list: only the changes listed in AC-001 count as Tighten, anything else is Weaken | a missed case should wait for the seal, not skip it | REVERSIBLE
- Existing tests that pass `--direction` (rule_edit.rs, custom_rules_cli.rs) drop the flag and keep every assertion; their weakening examples switch from a rename to a real weakening field | a rename is no longer a weakening | REVERSIBLE
- Voice rule changes move out of turn_context.rs (337 of 350 lines) into a new voice_rs/src/rule_actions/ folder | voice_rs/src already holds 8 files | REVERSIBLE
- Voice keyword matching uses whole words | "credit" must not mean "edit" | REVERSIBLE
- The handoff text pick moves from voice main.rs into a library function in ui_bridge.rs so a test can drive it | main.rs cannot be called from tests | REVERSIBLE
- The 4 UI tests keep their names and get stronger checks of today's Rust and pill code; no test is skipped or deleted | the 7 failures were stale checks, plus one real silent-speech bug | REVERSIBLE
- Close with `done --run "cargo test --release --offline -p leko-core -p leko-cli -p leko-voice && node --test tests/ui/*.mjs"` | contractctl refuses to close unless every test passes, so one UI failure blocks closing | REVERSIBLE
