# Contract: v1-guided-rule-editing

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open v1-guided-rule-editing` refuses a contract that is not complete.

## Goal

Make every real stage and sub-option reachable in the guided rule flow, add an explicit Rule Name step before save, upgrade `applied_edit` from timed site blocks only to universal rule editing and renaming through `core::allow_edit`, and carry structured `rule_form` and `rules_table` payloads between `voice_rs` and `leko-pill` so field jumps and row actions work end to end.

## Domains

Domains: data

## Acceptance criteria

- AC-001: The guided flow reaches every Target and Schedule sub-option: One-Time by duration or clock end time, Always On, Routine with days and start/end hours, Pomodoro with presets and custom work/break/cycles, and Time Limit and Session Limit across Daily, Weekly and Monthly.
  - evidence: `voice_rs/tests/v1_guided_editing/guided_flow.rs "every_target_and_schedule_suboption_is_reachable"`
  - breaker: Weekly or Monthly cannot be chosen from the guided flow even though core supports the period.
- AC-002: The guided flow offers Penalty (`Force Close` / `Force Minimize`) for App rules, Seal and Pass, and an explicit Rule Name step before final save offering three choices — use the suggested name, use the `Rule NNN` default, or type a name — plus a spoken name; no rule is silently named in guided setup.
  - evidence: `voice_rs/tests/v1_guided_editing/guided_flow.rs "penalty_seal_pass_and_explicit_name_are_offered"`
  - breaker: guided setup saves a target-derived name the user never chose, or an App rule cannot pick Minimize.
- AC-003: A one-turn spoken shortcut such as "Block YouTube for 1 hour" or "Minimize Discord weekdays 9 to 5, call it Work Focus" still completes in one turn, shows the populated Rule Form, and lets any field be tweaked or renamed afterwards.
  - evidence: `voice_rs/tests/v1_guided_editing/guided_flow.rs "one_turn_shortcut_shows_the_populated_rule_form"`
  - breaker: the shortcut saves without showing the form, or "call it Work Focus" is ignored.
- AC-004: `applied_edit` edits every rule type — Apps, Websites, Routines, Pomodoros, Usage Limits, Whole Device and Penalties — and renames rules, by direct spoken command or interactive edit mode; the "I can only change timed site blocks" line is gone.
  - evidence: `voice_rs/tests/v1_guided_editing/universal_edit.rs "every_rule_type_and_rename_is_editable"`
  - breaker: a Pomodoro or penalty edit still returns the timed-site-only limitation.
- AC-005: Every edit, including a rename, passes through `core::allow_edit`, and caller counts stay inside the spec lock.
  - evidence: `voice_rs/tests/v1_guided_editing/universal_edit.rs "every_edit_and_rename_passes_allow_edit"`
  - breaker: a weakening edit on a sealed rule lands immediately, or a new uncapped `allow_edit` caller appears.
- AC-006: `reply_card` carries a structured `rule_form` payload during guided create/edit and a `rules_table` payload on "What rules do I have?", and pill-side `jump_field` and table row actions (`edit`, `rename`, `toggle`, `delete`) are parsed and applied cleanly.
  - evidence: `voice_rs/tests/v1_guided_editing/rule_payloads.rs "rule_form_and_rules_table_round_trip_with_field_and_row_actions"`
  - breaker: a field jump or row click from the pill is dropped, or a table action mutates a different rule.
- AC-007: "What rules do I have?" yields one concise sentence plus the rules table, never a written or spoken list of every rule.
  - evidence: `voice_rs/tests/v1_guided_editing/rule_payloads.rs "rules_question_gives_one_sentence_and_a_table"`
  - breaker: the answer reads every rule name aloud in addition to the table.
- AC-008: `docs/spec/teacher_policy.toml` advances `spec_version` once and refreshes dialogue, ladder, edit_gate and penalty hashes so both `capability_lock` tests stay green.
  - evidence: `voice_rs/tests/capability_lock/main.rs "the_policy_file_hashes_match_the_code_the_terms_the_ladder_and_the_dialogue"`
  - breaker: a guided option or wording change alters a hashed part without a version bump.

## Checklist coverage

- DATA-1: field edits and row actions are applied once and write through the atomic core store -> criterion:AC-005
- DATA-2: a missing or malformed `rule_form` / `rules_table` payload is ignored rather than crashing the turn -> criterion:AC-006
- DATA-3: a rule saved by an earlier version still opens in edit mode and keeps its untouched fields -> criterion:AC-004

## Edge cases

- An empty typed name falls back to the suggested or numbered name instead of saving a blank name -> criterion:AC-002
- "call it" in a one-turn shortcut with no suggested name still produces a Rule NNN default -> criterion:AC-003
- A jump_field for a field id that is not in the current form is ignored -> criterion:AC-006
- A rename on a sealed rule goes through the seal check rather than landing immediately -> criterion:AC-005
- "What rules do I have?" with zero rules returns one short sentence and an empty table -> criterion:AC-007

## Out of scope

- Core `Penalty` variants, `allow_edit` strictness order, `rules.json` migration and core spoken string extraction (contract `v1-core-penalty-and-migration`).
- Native CALayer drawing and hit-testing of the form and table (contract `rule-form-and-table`).
- Usage tracking and charts, browser extension quick-add popup, reusable `*` Exceptions, App Window Titles, `All Users` scope, and new Seal/Pass unlock UIs.

## Decisions

- Reuse `reply_card` with new structured fields instead of new event types | the pill already parses `text`, `columns`, `rows` and `footer`, so the change is small and reversible | REVERSIBLE
- Route row actions through `footer_pick` with a `node` and `id` | reuses the existing composer chip protocol and its once-only guard | REVERSIBLE
- Require an explicit name choice before save | the user asked for no silent naming in guided setup | IRREVERSIBLE
- Keep one-turn shortcuts fast and show the form afterwards | speed and editability are both v1.0 requirements | REVERSIBLE
- Advance `spec_version` to `2026.12.4` once in this contract | contract 1 only aligns the pin and refreshes its own hashes | REVERSIBLE
