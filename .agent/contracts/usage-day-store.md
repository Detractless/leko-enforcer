# Contract: usage-day-store

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Leko keeps an accurate, fully local record of how long each Mac app and each website was used every day for the last 35 days. Sleep and a locked screen never inflate it, browser time is never counted twice, the daemon tells the rest of Leko which site is open, and the enforce loop stops rewriting files every second.

## Domains
Domains: data, web

## Acceptance criteria
- AC-001: `voice_rs/tests/dialogue_spec/word_checks.rs` is replaced by `word_checks/approved_sentences.rs`, `word_checks/reply_text.rs` and `word_checks/layout_rules.rs` (plus `mod.rs`). Every check that ran before still runs and passes. Each part is at most 349 lines. The fixed `voice_rs/src/main.rs` = 348 and `voice_rs/src` = 8 files counts are kept.
  - evidence: `voice_rs/tests/dialogue_spec/word_checks/layout_rules.rs "word_checks_split_keeps_every_check_and_stays_in_caps"`
  - breaker: a check is lost in the move, so a banned sentence or an over-cap file passes without notice.
- AC-002: Each local day has `usage-days/YYYY-MM-DD.json` in the Leko support folder, with two separate maps:
  - `apps`: bundle id to `{name, seconds, opens}`;
  - `sites`: domain with `www.` removed and lowercased, to `{seconds, opens}`.

  The Mac total is `sum(apps)` only, so one hour on youtube.com in Vivaldi adds 3600 s to `apps["com.vivaldi.Vivaldi"]` and 3600 s to `sites["youtube.com"]`, and the Mac total grows by 3600 s.
  - evidence: `core/tests/usage_days/main.rs "apps_and_sites_are_kept_apart_and_never_added_twice"`
  - breaker: site seconds are added into the Mac total, so an hour on YouTube counts as two.
- AC-003: Each enforce tick adds at most 2 s, to both the day file and the rule counters. Nothing is added while the screen is locked or the Mac is asleep. A 10-minute gap between ticks adds at most 2 s.
  - evidence: `cli/tests/usage_clock/main.rs "a_sleep_gap_or_locked_screen_adds_at_most_two_seconds"`
  - breaker: after waking from an hour of sleep, the totals and the rule counters jump by an hour.
- AC-004: At local midnight a new day file starts. Seconds from a session that crosses midnight are split by the date of each tick. At rollover, day files older than 35 days are deleted.
  - evidence: `core/tests/usage_days/main.rs "rollover_starts_a_new_day_and_keeps_35_days"`
  - breaker: the 36th day stays forever, or the minutes before midnight land in the new day.
- AC-005: A day file that is missing, empty or not valid JSON is renamed with a `.corrupt-` suffix plus the unix time (for example `2026-12-15.json.corrupt-1765800000`), logged once, and replaced by a fresh file. Other days are untouched.
  - evidence: `core/tests/usage_days/main.rs "a_corrupt_day_file_is_set_aside_and_reported"`
  - breaker: a corrupt file is overwritten in place and the day is lost without a trace.
- AC-006: Day files and `usage-state.json` are written to a temp file, synced and renamed. A write cut off halfway leaves the last good file readable.
  - evidence: `core/tests/usage_days/main.rs "a_write_cut_off_halfway_leaves_the_last_good_day_readable"`
  - breaker: a crash during a write leaves a half-written day file.
- AC-007: `GET /api/active-site` on `leko-daemon` returns `{"domain": "youtube.com", "seen_at": 1765800000000}` (unix ms) from memory:
  - it holds the last page the daemon evaluated, normalized like AC-002, with no disk read;
  - before any page it returns `{"domain": null}`;
  - the domain does not expire with age; only a newer evaluation replaces it;
  - non-web schemes (`chrome://`, `about:`, `file:`) are never stored.
  - evidence: `daemon/tests/active_site/main.rs "active_site_reports_the_last_evaluated_domain_without_expiring"`
  - breaker: the domain expires after a few seconds, so a long video on one tab stops counting.
- AC-008: While a known browser is the front app, each tick's seconds go to that browser in `apps` and to the `/api/active-site` domain in `sites`. With no domain, or the daemon unreachable within 300 ms, only `apps` grows. The enforce loop no longer reads `evaluations.jsonl` on each tick.
  - evidence: `cli/tests/usage_clock/main.rs "browser_time_goes_to_the_active_site_and_the_page_log_is_not_read"`
  - breaker: each tick still scans the whole page log, or a slow daemon stalls the tick.
- AC-009: The daemon moves `evaluations.jsonl` to `evaluations.1.jsonl` once it passes 5 MB, replacing any older copy, and starts a new file.
  - evidence: `daemon/tests/active_site/main.rs "the_page_log_rotates_at_five_mb_and_keeps_one_old_copy"`
  - breaker: the page log grows without limit.
- AC-010: Writes happen only when needed:
  - `usage-state.json` is written only when something changed, at most once every 30 s;
  - it is also written at once when a limit trips, at period rollover and on a clean stop (SIGTERM);
  - the day file is written at most once every 60 s, plus at once when the front app or site changes;
  - a 60 s run where nothing changes writes neither file.
  - evidence: `cli/tests/usage_clock/main.rs "usage_state_writes_only_when_dirty_and_flushes_on_trip_rollover_and_shutdown"`
  - breaker: a limit trips but the saved counter is 29 s old, so a restart gives that time back.
- AC-011: A `usage-state.json` written by `edd55e0` loads unchanged, and every rule counter keeps its period key, seconds and sessions after the upgrade.
  - evidence: `core/tests/usage_days/main.rs "an_old_usage_state_file_loads_and_keeps_its_counters"`
  - breaker: a renamed field resets every counter to zero on the first run after the update.
- AC-012: New code goes into subfolders where the folder is already at 8 files (`core/src/services/usage_days/`, plus new files under `daemon/src/site_routes/` and `daemon/src/live_cache/`). `cli/src/services/enforcement_loop.rs` and `usage_tracker.rs` stay at or under 349 lines. `daemon/src/page_facts.rs` and `src/blocker-extension/**` are not touched.
  - evidence: `voice_rs/tests/dialogue_spec/word_checks/layout_rules.rs "usage_day_store_files_stay_in_caps_and_off_protected_paths"`
  - breaker: the clock code is added to `usage_tracker.rs` and pushes it past 349 lines.

## Checklist coverage
- DATA-1 -> criterion:AC-006
- DATA-2 -> criterion:AC-005
- DATA-3 -> criterion:AC-011
- WEB-1 -> criterion:AC-008
- WEB-2 -> criterion:AC-007
- WEB-3 -> criterion:AC-007

## Edge cases
- The daemon is stopped or slow: the tick waits at most 300 ms, and only app time is added -> AC-008
- A video plays on a locked screen: no seconds are added to the app or the site -> AC-003
- A daylight-saving change or a manual clock change: each tick still adds at most 2 s, filed under the local date of that tick -> AC-003
- A session that crosses midnight is split between the two day files -> AC-004
- The disk is full during a write: the old file stays readable and the error is logged -> AC-006
- The user switches from Chrome to Safari without loading a page: the site stays Chrome's last page until Safari loads one -> out-of-scope: telling tabs apart per browser needs the extension, and that's Wave 3

## Out of scope
- Per-site or per-app limits. Limits still count per rule, as today.
- Any change to `src/blocker-extension/**` or `daemon/src/page_facts.rs`.
- Answering questions about usage or drawing the Usage Card (contract `usage-qa-and-card`).
- Keeping history longer than 35 days, and syncing or exporting usage.

## Decisions
- One JSON file per local day under `usage-days/`, kept 35 days, with separate `apps` and `sites` maps (approved D1) | a small file per day is cheap to rotate and easy to read, and needs no SQLite | REVERSIBLE
- Keep the per-rule counters for enforcement; the day files feed only Q&A and the card (approved D2) | limits already work per rule, and changing them would risk enforcement | REVERSIBLE
- The 2 s cap and the lock/sleep skip also apply to the rule counters | then "time left" and the card always agree | REVERSIBLE
- Detect a locked screen with `CGSessionCopyCurrentDictionary` (`CGSSessionScreenIsLocked`), and sleep by the 2 s cap | no extra process and no polling beyond the existing tick | REVERSIBLE
- `/api/active-site` lives in daemon memory, never expires with age, and `evaluations.jsonl` rotates at 5 MB (approved D3) | a site counts as long as its tab stays open, and the log can't grow without limit | REVERSIBLE
- `cli` and `voice_rs` read `/api/active-site` with a plain `std::net::TcpStream` GET (300 ms timeout; address from `LEKO_DAEMON_ADDR`, default `127.0.0.1:8765`) | builds run `--offline --locked`, so no new HTTP crate can be added, and tests can point it at a fake daemon | REVERSIBLE
- A site counts a new open when its domain changes or the browser returns to the front after more than 5 s away | this matches the 5 s away rule sessions already use | REVERSIBLE
- Write `usage-state.json` when it changed, at most every 30 s, and at once on a trip, at rollover and on SIGTERM (approved D4) | no counted time is lost, and the about 86k fsyncs a day stop | REVERSIBLE
- Split `word_checks.rs` first, as tests only | it is at the 349 cap and its checks are needed for every new `maeve.toml` line | REVERSIBLE
