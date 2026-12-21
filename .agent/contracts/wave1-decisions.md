# Wave 1 — one-page decision summary (2026-12-13)

Read-only probe complete. Three draft contracts created and validated (0 validator problems each); queue NOT opened, no `src/` edits, no builds.

## Queue split (proposed build order, 3 contracts in one queue)

1. `v1-core-penalty-and-migration` — Force Minimize Penalty, strictness order in `allow_edit`, rules.json migration with backup, core spoken-string extraction, spec-lock hash refresh.
2. `v1-guided-rule-editing` — guided flow completion, explicit Rule Name, universal editing, structured IPC, spec_version bump.
3. `rule-form-and-table` — native 2-column Rule Form and Inline Rules Table drawing.

## Decisions only you can make (one recommended answer each)

1. **Keep `ForceClosePenalty` as the default, add `ForceMinimize` as the second v1.0 variant?** Recommended: yes — backward compatible, matches the locked plan.
2. **On an active sealed rule, allow Minimize -> Close but block Close -> Minimize?** Recommended: yes — strictness order Close > Minimize, fail-closed.
3. **Minimize must hide windows (`kAXMinimizedAttribute` / `NSRunningApplication.hide()`) and never terminate, re-hiding on refocus?** Recommended: yes — preserves background work; this is the point of the feature.
4. **One-time backup `rules.pre-v1-migration.json`, then zero-padded ids with a persisted `next_rule_number` and cleaned legacy names?** Recommended: yes — recoverable and avoids reusing deleted ids.
5. **Guided save requires an explicit name choice (suggested / `Rule NNN` / typed / spoken), never a silent name?** Recommended: yes — as specified.
6. **Keep 1-turn shortcuts fast and show the populated Rule Form afterwards for tweaks/rename?** Recommended: yes.
7. **Use existing `reply_card` for `rule_form` / `rules_table`, and `footer_pick` for row actions, instead of new event types?** Recommended: yes — smallest change to the existing bridge.
8. **Spec lock: align the core test pin to `2026.12.3` in contract 1, then advance `spec_version` to `2026.12.4` once in contract 2?** Recommended: yes so `capability_lock` is green after every contract.
9. **New UI code lives only in `ui/src/native/inline_rules/`, with no header bar and no `#005` tag?** Recommended: yes — locked by you and gate-verified.

## Findings from the read-only probe

- **Pre-existing red gate:** `core/tests/capability_lock.rs:151` asserts `2026.12.1` while `docs/spec/teacher_policy.toml:3` says `2026.12.3`. Contract 1 fixes this; no build was run to confirm, it is read from source.
- **Half-wired, confirmed:** `Penalty` has one variant and no `Default`; `enforcement_loop.rs` hardcodes terminate and never reads `rule.penalty`; no minimize API exists; no rules.json migration or backup exists; `Period::Weekly`/`Monthly` unreachable from voice; no explicit name parser; `applied_edit` is limited to timed site blocks; `event_draft` is dead code; no `rule_form`/`rules_table`/`jump_field` keys anywhere.
- **String source:** real files are `core/src/domain/enforcement_bridge/browser_guard/guard_speech.rs` and `core/src/domain/schedule_eval.rs` (not `core/src/dialog/` or `core/src/config_time/`). maeve.toml already holds matching `[browser]` and `[pomodoro]` keys with `# was: core/...` comments.

## Verified new-file paths (real gate rule code: naming R1-R5, folder cap, line cap, entry fields — 0 problems)

- `v1-core-penalty-and-migration` (5): `core/src/store/rules_migration.rs`, `core/src/store/rule_name_cleanup.rs`, `cli/src/services/penalty_minimize/{mod,action,platform}.rs`
- `v1-guided-rule-editing` (10): `voice_rs/src/dialog/guided_completion/{mod,name_step,penalty_step,period_step}.rs`, `voice_rs/src/dialog/universal_edit/{mod,rule_edit,rename}.rs`, `voice_rs/src/dialog/rule_ipc/{mod,form_payload,table_payload}.rs`
- `rule-form-and-table` (6): `ui/src/native/inline_rules/{mod,form_spec,form_layers,table_layers,row_hits,row_hints}.rs`

All 21 paths: near-duplicate slug owners none, naming PASS, folder caps PASS (every target folder <= 8), line cap PASS (each budgeted <= 300 lines), Purpose/Failure/`Existing code checked` search re-run PASS.

Hard caps untouched: `ui/src/native/card_flow.rs` 349, `voice_rs/src/main.rs` 348, `voice_rs/src/replies.rs` 341; UI folders `native/`, `footer/`, `robot_art/` stay at 8 of 8.

## Helper hygiene for the build agents

- Never use `sed -i`, `perl -i` or shell redirection to edit build helpers; use the file editor for source changes.
- All tests offline and locked: `cargo test --offline --locked`, isolated `CARGO_TARGET_DIR`, `CARGO_BUILD_JOBS=2`.
- Keep free SSD >= 5,000 MB; live app and LaunchAgents untouched until queue merge.

## Out of scope for Wave 1

Usage tracking/charts, browser extension quick-add popup, reusable `*` Exceptions, App Window Titles, `All Users` scope, new Seal/Pass unlock UIs.
