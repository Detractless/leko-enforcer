# real-seal-proofs-and-passes: results before merge

Branch `feat/real-seal-proofs-and-passes`, commit `2ebc835`, saved online. It has **not** been merged into `main`.

`contractctl verify real-seal-proofs-and-passes --run` returned **17 of 17 criteria have evidence (test command passed)**.

| # | What a user can check | Evidence test | Result |
|---|---|---|---|
| AC-001 | Flags that claim a proof or make up a pass (`--proof-*`, `--pass`, `--elapsed-seconds`, `--engagement-pass` and the like) are refused with usage and exit 2 | cli/tests/arguments.rs `self_claimed_proof_and_pass_flags_are_refused_with_usage_and_exit_2` | pass |
| AC-002 | A countdown opens only after the stored start plus the wait, and the start expires a day after it is due | core/tests/proof_checks/delays.rs `countdown_unlocks_only_after_the_stored_start_plus_wait_and_expires_after_a_day` | pass |
| AC-003 | Moving the wall clock forward or back never shortens a wait | core/tests/proof_checks/clock_mark.rs `a_wall_clock_jump_forward_or_back_never_shortens_a_wait` | pass |
| AC-004 | Unlock commands refuse `--at` and `--zone`; read-only commands keep them; `request-unseal` works | cli/tests/proof_flows/unseal_and_prove.rs `unlock_commands_refuse_at_and_zone_and_read_only_commands_keep_them` | pass |
| AC-005 | Only the matching, due queued edit lands, and the enforcer tick applies it | core/tests/proof_checks/delays.rs `only_the_matching_due_queued_edit_lands_and_the_tick_applies_it` | pass |
| AC-006 | A typing challenge is used once, within 10 minutes, at human pace (15 chars/sec at most) | core/tests/proof_checks/typing.rs `typing_needs_the_issued_challenge_once_within_ten_minutes_at_human_pace` | pass |
| AC-007 | `edit-rule` on a typing seal asks on stderr and writes only on a correct answer; closed stdin, a typo, an empty answer or a too-fast answer fail closed | cli/tests/proof_flows/unseal_and_prove.rs `edit_rule_on_a_typing_seal_asks_a_challenge_and_writes_only_on_a_correct_answer` | pass |
| AC-008 | Partner passwords are salted, hashed, checked in constant time, and locked for 15 minutes after 5 wrong tries | core/tests/proof_checks/password.rs `partner_password_is_salted_hashed_checked_in_constant_time_and_rate_limited` | pass |
| AC-009 | An old raw password is checked once and saved back as a hash | core/tests/proof_checks/password.rs `a_legacy_raw_password_is_checked_once_and_rehashed_atomically` | pass |
| AC-010 | A custom verifier unlocks only on a real "satisfied" exit from the rule's pinned add-on | core/tests/native_verifier.rs `the_rules_own_verifier_spec_runs_and_only_a_real_satisfied_exit_unlocks` | pass |
| AC-011 | A task seal runs its verifier spec or asks for the task text back | core/tests/proof_checks/typing.rs `a_task_seal_runs_its_spec_or_asks_the_task_text_back` | pass |
| AC-012 | Edit windows and active schedules (with buffer) are enforced, including windows past midnight | core/tests/proof_checks/windows.rs `edit_windows_and_active_schedule_with_buffer_are_enforced` | pass |
| AC-013 | `request-pass` uses only the rule's own pass and real checks | cli/tests/proof_flows/pass_request.rs `request_pass_uses_only_the_rules_own_pass_and_real_checks` | pass |
| AC-014 | The daemon lifts a rule in `/api/policy` and `/api/evaluate` only while its earned pass is active, and the pass state changes the verdict cache key | daemon/tests/policy_and_speech.rs `policy_lifts_a_rule_only_while_its_earned_pass_is_active` | pass |
| AC-015 | Maeve "start unlock for RULE" starts a countdown; typing and password seals are refused | voice_rs/tests/turn_context_and_pass_k.rs `maeve_starts_a_countdown_unlock_and_refuses_challenge_seals` | pass |
| AC-016 | Proof state saves atomically; a corrupt file refuses unlocks and is never overwritten | core/tests/proof_checks/proof_state.rs `proof_state_saves_atomically_and_a_corrupt_file_refuses_unlocks_without_overwrite` | pass |
| AC-017 | Files stay at or under 350 lines, folders at or under 8 code files, and protected paths stay unchanged | cli/tests/guardrails.rs `shape_limits_protected_paths_and_fixed_flags_hold` | pass |

## Suites

| Suite | Result on this branch | Result on `main` |
|---|---|---|
| Rust: core, cli, daemon, voice | 232 passed, 0 failed, 7 ignored (long model probes) | - |
| Python `tests/python` | 74 run: 6 fail, 60 errors, 2 skipped | the same 66 tests fail on `main` |
| JS `tests/**/*.test.mjs` | 96 run: 38 pass, 57 fail, 1 skipped | the same 57 tests fail on `main` |

The Python and JS failures were already on `main`. They point at modules that were removed earlier, such as `voice/`, `src/daemon/` and `tests/src/browser-extension/`. This branch adds no new failures there.

## Notes

- `daemon/tests/worker_lifecycle.rs` `facts_blob_reaches_glide...` was also failing on `main`. With zero default rules, a page with no rules never calls GLiDE. The test now turns on the nsfw pack so it covers the real website check again.
- The Python tests now point at the files' new paths and no longer use the removed flags. `cli/tests/arguments.rs` is 349 lines, because an older Python check wants fewer than 350.
- All 6 live binaries were checked by sha256 after every build. `~/bin` and the LaunchAgents were not touched. Free disk space is 8.4 GB.
- `src/blocker-extension/` and `glide/src/msi/` are unchanged. No em or en dashes were added.
- Left out of the commit: `.agent/features.json`, `.agent/plans/ACTIVE.md` and the contract files.
