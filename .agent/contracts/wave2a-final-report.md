# Wave 2A final report (queue `wave2a`, branch `feat/wave2a`, 2026-12-15)

The queue is ready to merge. Nothing has been merged to `main`. `target/release`, the live binaries and the LaunchAgents are untouched.

## Commits on `feat/wave2a` (based on `main` at `edd55e0`)
| Commit | Contract | Criteria | Closing run |
|---|---|---|---|
| `0155c14` | usage-day-store | 12/12 | core `usage_days` + `capability_lock`; cli `usage_clock`; daemon `active_site` + `guardrails`; voice `dialogue_spec` + `site_candidates` + `capability_lock` + `guardrails` |
| `3474cf1` | usage-qa-and-card | 12/12 | voice `usage_answers` + `dialogue_spec` + `capability_lock` + `site_candidates` + `guardrails`; core `capability_lock` + `banned_words`; pill `--lib usage_card` |
| `3b6aa2d` | quick-add-this-tab | 8/8 | voice `quick_add_tab` (8/8) + `usage_answers` (5) + `dialogue_spec` (27) + `capability_lock` (3) + `site_candidates` (13) + `guardrails` (4); core `capability_lock` (4) + `banned_words` (4) |

Every closing run passed live, with 0 failures.

## Failures that predate this work (seen on `edd55e0`, not fixed)
- cli `website_rules`: 8 failures, because `--at` is refused (`cli/src/arguments.rs:88`).
- cli `guardrails`: 4 failures (`shape_limits_protected_paths_and_fixed_flags_hold`, `new_messages_have_no_long_dashes_and_protected_paths_hold`, `native_pill_keeps_protected_paths_and_layout_rules`, `renames_keep_layout_caps_and_leave_protected_files_unchanged`).
- cli `proof_flows`: 1 failure (the pomodoro test).
- core `native_shape`: 1 failure.
- daemon `wave2` test target does not compile, because it imports the missing `leko_voice::seal_gate::UNREADABLE`.

**Made worse by Wave 2A:** the folder-entry check in cli `guardrails` counts subfolders. Contract 1's new subfolders bring `cli/src/services` and `core/src/services` to 9 entries each, up from 8. The check already failed on `main`, where `core/tests` had 13 entries and `core/src/models` had 9.

## Guard and contract changes
- `voice_rs/tests/site_candidates/main.rs`: a daemon allowlist (`WAVE2A_DAEMON`) with 6 approved source entries plus the contract's own `daemon/tests/active_site/`. `page_facts.rs`, the blocker extension, page regions and enforcers stay locked.
- `voice_rs/tests/guardrails.rs`: allows `ui/src/native/inline_rules/usage_card/` and 6 card-shell/thread hook files.
- `voice_rs/tests/dialogue_spec/word_checks/layout_rules.rs`: allows `voice_rs/src/dialog/usage_answers/` and `voice_rs/src/dialog/quick_add/`.
- `quick-add-this-tab` AC-008 evidence was repointed, with the user's approval, to `voice_rs/tests/quick_add_tab/main.rs "the_extension_and_protected_digest_stay_unchanged"`. The criterion and breaker text are unchanged. The file was relocked.

## Process notes
- Helper 2 changed `maeve.toml` with a shell heredoc, which broke the edit rule. The result was checked by tests.
- An early baseline worktree and its target folder filled the disk, then disappeared before I removed them.
- Helper 3 was cut off once by a network error and resumed.
- AC-008 note: "its guard test still passes" holds only for the digest part. The cli guard test itself still fails on the folder-count check, as it did before.

## Known limits of quick-add (from helper 3)
- The daemon GET client is duplicated in voice (`active_site.rs`) and cli.
- Nothing polls the front app.
- "Add this site to <unknown rule>" does not finish when the follow-up is only the rule name.
- The saved rule keeps the suggested name ("YouTube").

## Files near the caps
- `voice_rs/src/dialog/actions/turn_steps.rs`: 349 lines.
- `voice_rs/src/main.rs`: 348 lines.
- `voice_rs/src/dialog/replies.rs`: 347 lines.

## Cleanup
`target/wave2a` is deleted. Free disk space is 9,508 MB.
