# Contract: v1-core-penalty-and-migration

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open v1-core-penalty-and-migration` refuses a contract that is not complete.

## Goal

Lock v1.0 app penalties to `Force Close Penalty` (default) and `Force Minimize Penalty`, with strictness order `Force Close` > `Force Minimize` in `core::allow_edit` and Minimize never killing an app process; automatically migrate an existing `rules.json` to zero-padded sequential ids with a one-time backup and cleaned legacy names; and move the remaining hardcoded Pomodoro and browser-guard sentences out of `core/src/` into `voice_rs/dialogue/maeve.toml`.

## Domains

Domains: data

## Acceptance criteria

- AC-001: The `Penalty` enum has exactly `ForceClosePenalty` (the default) and `ForceMinimize`, with canonical display names `Force Close Penalty` and `Force Minimize Penalty`.
  - evidence: `core/tests/v1_penalty.rs "the_penalty_enum_has_close_and_minimize_with_default_close"`
  - breaker: a third penalty variant or a missing `ForceMinimize` reaches the store and the pill cannot offer Minimize.
- AC-002: On an active sealed rule, `core::allow_edit` accepts Minimize -> Close as tightening and blocks Close -> Minimize as weakening, fail-closed.
  - evidence: `core/tests/v1_penalty.rs "minimize_upgrades_to_close_but_close_downgrade_is_blocked"`
  - breaker: a sealed rule can be weakened by switching `Force Close` to `Force Minimize` without waiting for the seal.
- AC-003: With `Force Minimize Penalty`, the enforcer never calls terminate or force-quit; it minimizes or hides every window of the blocked app (`kAXMinimizedAttribute` / `NSRunningApplication.hide()`) and re-hides it whenever it is focused or unminimized, until the pass or schedule ends the block.
  - evidence: `cli/tests/v1_force_minimize.rs "force_minimize_never_terminates_and_rehides_windows"`
  - breaker: a background download, a playing track or an unsaved document is killed when the rule should only hide the app.
- AC-004: On first startup, an existing `rules.json` is copied to `rules.pre-v1-migration.json` before any rewrite, then stored ids become `rule-001`, `rule-002`, ... with a persisted monotonic `next_rule_number` so a deleted number is never reused.
  - evidence: `core/tests/v1_rules_migration.rs "migration_backs_up_once_and_uses_monotonic_padded_ids"`
  - breaker: the original file is lost before backup, or a later rule reuses the id of a deleted rule and inherits its pass and usage state.
- AC-005: Migration strips a leading `"Block "` prefix and a `"the … app"` wrapper from stored names (`"Block YouTube"` -> `"YouTube"`, `"Block the Vivaldi app"` -> `"Vivaldi"`) and disambiguates collisions with a numeric suffix (`"Anki 2"`).
  - evidence: `core/tests/v1_rules_migration.rs "legacy_block_and_the_app_wrappers_are_stripped_and_duplicates_numbered"`
  - breaker: a migrated rule still reads `"Block ..."` in the pill, or two rules end up with the same display name.
- AC-006: No user-facing English sentence remains hardcoded in `core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs` or `core/src/domain/schedule_eval.rs`; all roughly fourteen Pomodoro and browser-guard strings resolve from `voice_rs/dialogue/maeve.toml`.
  - evidence: `voice_rs/tests/v1_dialogue_wording.rs "no_user_facing_sentence_is_hardcoded_in_core"`
  - breaker: a Pomodoro or browser sentence is edited in the dialogue file but the spoken line stays old because core still holds a literal.
- AC-007: A missing, empty or corrupt `rules.json` is reported plainly and left untouched; migration never overwrites data it could not parse.
  - evidence: `core/tests/v1_rules_migration.rs "corrupt_or_missing_rules_json_is_reported_and_left_untouched"`
  - breaker: a corrupt file is silently replaced with an empty store.
- AC-008: `capability_lock` is green: `docs/spec/teacher_policy.toml` refreshes the penalty, edit_gate and dialogue hashes, and the pre-existing core test pin mismatch (`core/tests/capability_lock.rs` asserted `2026.12.1` while the policy said `2026.12.3`) is aligned to the policy file.
  - evidence: `core/tests/capability_lock.rs "the_core_hashes_match_the_policy_file"`
  - breaker: `capability_lock` is already red before Wave 1, so a real hash regression looks like the same old failure.

## Checklist coverage

- DATA-1: the backup and rewrite are atomic, and a crash leaves either the old file or the migrated file readable -> criterion:AC-004
- DATA-2: a missing, empty or corrupt rules file is reported and nothing is overwritten -> criterion:AC-007
- DATA-3: a rules file written by an earlier version still loads after id and name normalization -> criterion:AC-005

## Edge cases

- An empty or absent `rules.json` produces an empty store and no backup file -> criterion:AC-007
- A second startup on an already migrated file does not create another backup or renumber ids -> criterion:AC-004
- Two stored names normalize to the same display name and need distinct suffixes -> criterion:AC-005
- A blocked app has no windows yet, or is already minimized, so the hide path is a no-op that keeps the rule active -> criterion:AC-003
- A whole-device rule carries no penalty and must not be given one -> out-of-scope: whole-device actions are unchanged by v1.0 penalties

## Out of scope

- Guided flow stages, explicit rule naming, universal rule editing and structured IPC (contract `v1-guided-rule-editing`).
- Native pill form and table drawing (contract `rule-form-and-table`).
- Usage tracking and charts, browser extension quick-add popup, reusable `*` Exceptions, App Window Titles, `All Users` scope, and new Seal/Pass unlock UIs.

## Decisions

- Keep `ForceClosePenalty` as the default | existing rules and callers keep their behavior | REVERSIBLE
- Allow Minimize -> Close on a sealed rule and block Close -> Minimize | the strictness order Close > Minimize is the v1.0 lock | IRREVERSIBLE
- Minimize through AX minimized attribute and `NSRunningApplication.hide()`, never terminate | the point is to keep background work alive | IRREVERSIBLE
- One-time backup named `rules.pre-v1-migration.json` | user-specified, recoverable, cheap | REVERSIBLE
- Align core test pin to the current `2026.12.3` policy version here, refresh the affected hashes without a version bump, and let contract 2 advance `spec_version` once | each contract must close with `capability_lock` green | REVERSIBLE
