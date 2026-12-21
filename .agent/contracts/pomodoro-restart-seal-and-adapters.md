# Contract: pomodoro-restart-seal-and-adapters

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Three rule pieces that are only planned today become real. A Restart Seal opens only after a real macOS reboot that follows an unlock request. A Pomodoro Schedule blocks during work blocks and lifts during breaks. Pure Rust site sections in the daemon let a rule block one part of YouTube, Reddit or X across single-page route changes, with no change to the browser extension or the Facts Blob.

## Domains
Domains: cli, data, web

## Acceptance criteria
- AC-001: A rule with `{"kind":"restart_seal"}` saves, loads, and shows as "Restart Seal" in `show-rule` and `list-rules`. `RestartSeal` and `PomodoroSchedule` leave the banned-term list in the vocabulary test; the Community linked terms stay banned.
  - evidence: cli/tests/proof_flows/restart_seal.rs "a_restart_seal_rule_saves_and_shows_as_restart_seal"
  - breaker: the store rejects the new seal, output prints a raw debug name, or the vocabulary test still bans the new names.
- AC-002: A restart seal allows a weakening only when the unlock was requested on an earlier boot, the current boot id differs, and the current uptime is under 24 hours. On the same boot, a wall clock jump of 30 days either way or a restart of the Leko processes leaves it sealed.
  - evidence: core/tests/proof_checks/restart.rs "a_restart_seal_opens_only_after_a_real_reboot_that_follows_the_request"
  - breaker: a wall clock jump, a `leko-enforcer` restart, a reboot with no request before it, or a reboot more than 24 hours old unlocks the seal.
- AC-003: The boot id comes from `kern.bootsessionuuid`, falls back to `kern.boottime`, and an unreadable boot (`unknown-boot`) on either side never satisfies a restart seal; the real boot id on this Mac is readable and the same across two reads.
  - evidence: core/tests/proof_checks/restart.rs "an_unknown_boot_on_either_side_fails_closed_and_the_real_boot_id_is_stable"
  - breaker: two unreadable boots count as a reboot, or the boot id changes between two reads in one boot.
- AC-004: `leko request-unseal RULE` on a restart seal stores the request and prints "Unlock started for RULE. Restart your Mac to finish it."; asking again keeps the first request; `edit-rule` that weakens is refused on the same boot and allowed after a new scripted boot; a corrupt proof file refuses and is left as it was.
  - evidence: cli/tests/proof_flows/restart_seal.rs "request_unseal_on_a_restart_seal_unlocks_only_after_a_new_boot"
  - breaker: the CLI unlocks on the same boot, a second request replaces the first, or a corrupt proof file is overwritten.
- AC-005: Maeve's "start unlock for RULE" on a restart seal stores the request and says "Unlock started for RULE. Restart your Mac to finish it."; "turn off RULE" is refused before a new boot and works after one through the passive proof.
  - evidence: voice_rs/tests/pomodoro_restart_voice/main.rs "maeve_starts_a_restart_unlock_and_turns_off_only_after_a_new_boot"
  - breaker: voice treats the restart seal as a challenge seal and refuses it, or turns the rule off before a reboot.
- AC-006: `PomodoroSchedule { work_minutes, break_minutes, cycles, started_at }` is idle before a start, then alternates work and break for `cycles` work blocks with a break between each, then is finished. The minute a work block ends is a break. A session that crosses midnight keeps going, and the enforcer's rule decision is active only during work.
  - evidence: core/tests/pomodoro_schedule.rs "pomodoro_phases_follow_work_break_cycles_across_midnight"
  - breaker: an off-by-one at a phase edge, an extra or missing break, a session that ends or restarts at midnight, or the enforcer blocking during a break.
- AC-007: `create-rule` accepts work 5 to 180 minutes, break 1 to 60 minutes, cycles 1 to 12, and `started_at` empty or valid RFC 3339; anything else prints usage on stderr, exits 2 and writes nothing. A rules file from before this feature loads unchanged.
  - evidence: cli/tests/proof_flows/pomodoro.rs "create_rule_checks_pomodoro_limits_and_old_rules_still_load"
  - breaker: 0 minutes of work or 500 cycles is accepted, or the new variant breaks loading an older rules file.
- AC-008: `leko start-pomodoro --id RULE` sets `started_at` to now without a proof, even on a sealed rule. A second start while the session runs says it is already running, exits 1 and changes nothing. A finished session can start again. Stopping early or changing the minutes on a sealed rule is refused by the seal. Missing or wrong arguments print usage and exit 2.
  - evidence: cli/tests/proof_flows/pomodoro.rs "start_pomodoro_is_a_tighten_and_stopping_early_needs_the_seal"
  - breaker: a second start resets the work timer, starting asks for a proof, or a sealed rule stops early with no proof.
- AC-009: `check-status` shows "Pomodoro: work, 18 minutes left, cycle 2 of 4", "Pomodoro: break, 4 minutes left, cycle 2 of 4", "Pomodoro: not started" or "Pomodoro: finished"; `--json` has `phase`, `minutes_left`, `cycle` and `cycles`.
  - evidence: cli/tests/proof_flows/pomodoro.rs "check_status_shows_the_pomodoro_phase_and_minutes_left"
  - breaker: the status says work during a break, or minutes left is off by one.
- AC-010: The daemon follows the phases. `/api/policy` lists a Pomodoro rule's sites only during work. The `/api/evaluate` rules hash differs between work and break, so an ALLOW cached during a break is not reused once work starts. An earned pass still lifts the rule during work.
  - evidence: daemon/tests/site_sections/main.rs "policy_and_cache_key_follow_pomodoro_work_and_break"
  - breaker: the browser stays blocked during a break, or a cached break verdict lets a page through during work.
- AC-011: Maeve's "start pomodoro for RULE" starts the session and says "Pomodoro started for RULE: 25 minutes of work, then a 5 minute break, 4 cycles." While it runs she says it is already running with the work minutes left. On a rule with no Pomodoro schedule she says "RULE doesn't have a Pomodoro schedule. Nothing changed."
  - evidence: voice_rs/tests/pomodoro_restart_voice/main.rs "maeve_starts_a_pomodoro_and_reports_one_already_running"
  - breaker: voice restarts a running session, or edits a rule that has no Pomodoro schedule.
- AC-012: A pure Rust route reader in the daemon names the route of a URL. YouTube gives home, watch, shorts, search or channel, and handles `m.`, `www.`, `music.` and `youtu.be` links. Reddit gives home, subreddit with its name, post or search. X and twitter.com give home, profile, status or explore. Case, trailing slashes and query strings do not change the result, and other sites get no route.
  - evidence: daemon/tests/site_sections/main.rs "site_routes_classify_youtube_reddit_and_x_urls"
  - breaker: a `youtu.be` or mobile link, a trailing slash or an upper case path falls through, or an unrelated site gets a route.
- AC-013: A site entry with a path, such as `youtube.com/shorts` or `reddit.com/r/nba`, blocks only that section. `/api/policy` leaves the whole domain out. `/api/evaluate` on a matching URL returns BLOCK naming the rule, without calling GLiDE. Other pages on the same site are not blocked by that rule. An earned pass lifts it. With the same title and html, evaluating `/watch` and then `/shorts` gives BLOCK the second time, because the route is in the cache key.
  - evidence: daemon/tests/site_sections/main.rs "a_section_entry_blocks_only_its_section_across_spa_route_changes"
  - breaker: a path entry still blocks the whole domain, a shorts page reuses a cached watch verdict, or GLiDE is called for a section block.
- AC-014: The Facts Blob line and the GLiDE input stay byte-identical. For fixture pages (YouTube watch, YouTube shorts, a Reddit thread and a plain article), `page_facts_line` and `glide_input_for` match golden strings recorded from `main` before this feature.
  - evidence: daemon/tests/site_sections/main.rs "facts_blob_and_glide_input_stay_byte_identical"
  - breaker: a route adds, trims or reorders any text in the facts line or the GLiDE input.
- AC-015: Every code file is at most 350 lines, every folder has at most 8 code files, `src/blocker-extension/` and `glide/src/msi/` are unchanged, and new user-facing or spoken messages have no em or en dashes.
  - evidence: cli/tests/guardrails.rs "new_messages_have_no_long_dashes_and_protected_paths_hold"
  - breaker: a new file over 350 lines, a ninth code file in a folder, a change under a protected path, or a dash in a new message.

## Checklist coverage
- CLI-1 -> criterion:AC-007
- CLI-2 -> criterion:AC-008
- CLI-3 -> criterion:AC-004
- DATA-1 -> criterion:AC-004
- DATA-2 -> criterion:AC-004
- DATA-3 -> criterion:AC-007
- WEB-1 -> out-of-scope: section blocks are decided in the daemon before any GLiDE call, so no new request or timeout is added; the existing evaluate timeout is kept.
- WEB-2 -> criterion:AC-012
- WEB-3 -> criterion:AC-013

## Edge cases
- A reboot that happened before the unlock request -> AC-002
- `kern.bootsessionuuid` cannot be read -> AC-003
- The Leko LaunchAgents restart with no OS reboot -> AC-002
- `request-unseal` twice on a restart seal -> AC-004
- A Pomodoro session that crosses midnight -> AC-006
- `start-pomodoro` during a break of a running session -> AC-008
- A rule with both an Active Schedule Seal and a Pomodoro Schedule: the seal clears only in a break longer than twice its buffer -> out-of-scope: kept as the windows check does today; noted in check-status help.
- A `youtu.be/ID` link or `m.youtube.com/shorts/ID` -> AC-012
- An SPA route change from `/watch` to `/shorts` with the same title -> AC-013
- The wall clock moved forward during a Pomodoro session -> out-of-scope: Pomodoro uses the wall clock like every other schedule; a clock-proof schedule needs its own contract.

## Out of scope
- Any change to `src/blocker-extension/`, `glide/src/msi/` or `~/Projects/msi-kroko-stt`.
- Any change to the Facts Blob format or the GLiDE input text, and any AI model-speed gate (the Speed Lab owns model speed).
- Creating restart seals or Pomodoro rules by voice; voice only starts an unlock or a session.
- Site sections for sites other than YouTube, Reddit and X.
- Making the extension's own text adapters reach GLiDE; today the daemon uses the html facts line whenever html is sent.

## Decisions
- Restart proof is a changed boot id (`kern.bootsessionuuid`, then `kern.boottime`) plus uptime under 24 hours, never the wall clock | only a real OS reboot changes it; restarting Leko or the clock does not | REVERSIBLE
- A restart seal needs an unlock request before the reboot | otherwise any reboot would open every restart seal | REVERSIBLE
- The restart request reuses F4's `UnsealRequest` in the proof state | no new proof-state field, so no version change | REVERSIBLE
- `started_at` lives in the rule's schedule in rules.json; starting is a tighten, stopping or editing is a weaken | the daemon and enforcer already read rules.json; the seal guards early stops | REVERSIBLE
- Pomodoro limits: work 5 to 180, break 1 to 60, cycles 1 to 12; idle before start, idle again when finished | sensible bounds that a test can check | REVERSIBLE
- Pomodoro uses the wall clock like every other schedule | changing every schedule to the uptime clock is a separate job | REVERSIBLE
- Site routes live only in a new `daemon/src/site_routes/` folder | the extension already sends evaluate again on every SPA route change | REVERSIBLE
- A site entry with a path blocks only its section | today `youtube.com/shorts` blocks all of youtube.com | REVERSIBLE
- The route goes into the cache key only, never into the Facts Blob or the GLiDE input | keeps the Facts Blob byte-identical | REVERSIBLE
- New tests go in `core/tests/proof_checks/restart.rs`, `core/tests/pomodoro_schedule.rs`, `cli/tests/proof_flows/`, `daemon/tests/site_sections/` and `voice_rs/tests/pomodoro_restart_voice/` | the top test folders are full or nearly full | REVERSIBLE
- Close with `done --run "cargo test --release --offline -p leko-core -p leko-cli -p leko-daemon -p leko-voice --no-fail-fast"` after a `--no-run` warm-up | the check gives up after 120 s on a cold build | REVERSIBLE
