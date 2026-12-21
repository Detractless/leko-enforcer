# F5 pomodoro-restart-seal-and-adapters: summary

Branch `feat/pomodoro-restart-seal-and-adapters`, commit `6ea36ea`, saved online. Not merged into `main`.
`contractctl verify --run`: 15 of 15 criteria have evidence, test command passed.

| # | What a user can check | Evidence test | Result |
|---|---|---|---|
| AC-001 | Restart Seal saves, loads and shows as "Restart Seal" | `cli/tests/proof_flows/restart_seal.rs` a_restart_seal_rule_saves_and_shows_as_restart_seal | pass |
| AC-002 | Opens only after a reboot that follows the request; clock jumps and Leko restarts do nothing | `core/tests/proof_checks/restart.rs` a_restart_seal_opens_only_after_a_real_reboot_that_follows_the_request | pass |
| AC-003 | Unknown boot fails closed; real boot id is stable | `core/tests/proof_checks/restart.rs` an_unknown_boot_on_either_side_fails_closed_and_the_real_boot_id_is_stable | pass |
| AC-004 | `leko request-unseal` on a restart seal, first request kept, corrupt proof file left alone | `cli/tests/proof_flows/restart_seal.rs` request_unseal_on_a_restart_seal_unlocks_only_after_a_new_boot | pass |
| AC-005 | Maeve "start unlock" on a restart seal; "turn off" only after a new boot | `voice_rs/tests/pomodoro_restart_voice/main.rs` maeve_starts_a_restart_unlock_and_turns_off_only_after_a_new_boot | pass |
| AC-006 | Pomodoro phases: N work blocks, N-1 breaks, finished when block N ends, crosses midnight | `core/tests/pomodoro_schedule.rs` pomodoro_phases_follow_work_break_cycles_across_midnight | pass |
| AC-007 | `create-rule` limits (work 5-180, break 1-60, cycles 1-12), old rules still load | `cli/tests/proof_flows/pomodoro.rs` create_rule_checks_pomodoro_limits_and_old_rules_still_load | pass |
| AC-008 | `leko start-pomodoro` is a tighten; second start changes nothing; early stop needs the seal | `cli/tests/proof_flows/pomodoro.rs` start_pomodoro_is_a_tighten_and_stopping_early_needs_the_seal | pass |
| AC-009 | `check-status` shows phase and minutes left, plus JSON fields | `cli/tests/proof_flows/pomodoro.rs` check_status_shows_the_pomodoro_phase_and_minutes_left | pass |
| AC-010 | Daemon policy and cache key follow work and break; pass still lifts | `daemon/tests/site_sections/main.rs` policy_and_cache_key_follow_pomodoro_work_and_break | pass |
| AC-011 | Maeve "start pomodoro"; already running (work or break) changes nothing | `voice_rs/tests/pomodoro_restart_voice/main.rs` maeve_starts_a_pomodoro_and_reports_one_already_running | pass |
| AC-012 | Route reader for YouTube, Reddit, X (m., www., music., youtu.be, twitter.com) | `daemon/tests/site_sections/main.rs` site_routes_classify_youtube_reddit_and_x_urls | pass |
| AC-013 | `youtube.com/shorts`, `reddit.com/r/nba`, `x.com/explore` block only their section, before GLiDE | `daemon/tests/site_sections/main.rs` a_section_entry_blocks_only_its_section_across_spa_route_changes | pass |
| AC-014 | Facts Blob and GLiDE input byte-identical to goldens from `main` | `daemon/tests/site_sections/main.rs` facts_blob_and_glide_input_stay_byte_identical | pass |
| AC-015 | No long dashes, protected paths unchanged, 350 lines and 8 files per folder | `cli/tests/guardrails.rs` new_messages_have_no_long_dashes_and_protected_paths_hold | pass |

## Test runs
- Rust core, cli, daemon, voice: 46 suites, 247 passed, 0 failed, 7 ignored (already marked ignored before F5).
- GLiDE guardrails 7 of 7. JS `tests/js` 21 of 21. UI `tests/ui/*.mjs` 9 of 9, run against F5-built `leko` and `leko-pill`.

## Notes
- A pasted full link such as `https://news.example/a` still blocks the whole site, as before. A link with a scheme counts as a section only when it names a YouTube, Reddit or X section, such as `https://www.youtube.com/shorts/`.
- Restoring the live binaries by copying over them in place made new launches of `leko-pill` get killed by macOS. The restore now writes a fresh file and swaps it in. All 6 live binaries were re-restored, match their checksums, and start cleanly. The running LaunchAgents were never restarted.
- Free space fell from 7.3 GB to 4.5 GB because another session's lab is writing large `synthetic.krokom` files. F5's build folder stayed at 5.8 GB.
