# Wave 2 probe and decisions (read-only, at edd55e0, 2026-12-14)

Probe only: 0 `src/` edits, 0 builds, no queue opened. The `enforcer/src` you named doesn't exist. The enforce loop is in `cli/src/services/`, and `enforcers/browser` is a thin re-export crate. "Setup E" isn't a name in the repo; I read it as the review step (`voice_rs/src/dialog/rule_form/review_step.rs:32`).

## 1. Usage store, limits and Usage Card

**Tracked today**
- **Limit model.** `leko enforce` samples the front app and visible windows once a second (`cli/src/services/enforcement_loop.rs:48,205`). The limits are `TimeLimit{minutes,period}` and `SessionLimit{max_sessions,period}`, with `Period` Daily, Weekly or Monthly (`core/src/models/schedule.rs:5-9,89-92`).
- **Counters.** Each rule keeps one period of counters (`period_key`, `active_seconds`, `sessions`, `session_open`) in `~/Library/Application Support/Leko/<rules>.usage-state.json` (`core/src/services/usage_state.rs:34-97`).
- **Rollover.** At rollover the old period is overwritten (`:174-181`), so no history is kept.
- **Enforcement.** Daily, weekly and monthly per-rule limits already work for apps; they terminate the app (`enforcement_loop.rs:247`).
- **Websites.** Websites have no counter of their own. The current site is guessed from the last row of the daemon's `evaluations.jsonl` (`cli/src/services/os_executor.rs:162-167`), and those rows have no timestamp (`daemon/src/evaluate.rs:88-98`).
- **Voice and UI.** No voice intent answers time spent or time left; `[status]` in `maeve.toml:358-388` covers rules only. No usage chart exists. The pill shows only the first Time Limit countdown (`enforcement_loop.rs:285-299`).

**Gaps**
- **(a) Limits.** One counter is shared by every target of a rule. Site time is approximate.
- **(b) Q&A.** "YouTube today" and "most this week" are impossible, because there are no per-target or per-day totals. "Time left" is possible per rule through `budget_status`.
- **(c) Card.** The 7-day history and top-target totals are not stored.
- **Idle cost.** A 1 s tick rewrites usage-state with fsync even when nothing changed. Guess: about 86k fsyncs a day.
- **Growing cost.** With a browser in front, each tick reads all of `evaluations.jsonl`, which is never rotated.

## 2. Seals, passes and "Leko app" dead ends

**Seals.** There are 10, all gated in core (`core/src/models/seal.rs:24-57`, `core/src/domain/seal_eval/mod.rs:87-110`).
- **Creatable by voice:** Countdown and ActiveSchedule (`confirm_steps.rs:74-80`).
- **Unlockable by voice:** Countdown and Restart (only if a Restart seal already exists) (`seal_gate/unlock_start.rs:45-88`).
- **CLI only:** Typing, Task, PartnerPassword (5 tries, then a 15 min lock), CustomVerifier and QueuedDelay (`cli/src/commands/proofs/gather.rs:83-170`).
- **Clock only:** EditWindow.

**Passes.** `Pass` is `NoPass` or `EarnPass{requirement,length,cap}` (`core/src/models/pass.rs:32-39`).
- **End to end by voice:** EngagementPass only.
- **CLI only:** Countdown and Typing passes. Voice can attach them but never grants them (`seal_gate/pass_grant.rs:77-86`). CustomVerifier is CLI only.
- **Data types only:** Physical and Mental passes. No core check exists for Mental.

**Edit Rule.** Voice edits only the name, penalty, schedule and target (`rule_edit/read_edit.rs:31-37`).

**Dead-end keys** (`voice_rs/dialogue/maeve.toml`):
| Key | Line | Used at |
|---|---|---|
| `pass.reason_countdown` | 521 | `pass_grant.rs:81` |
| `pass.reason_other` | 523 | `pass_grant.rs:86` |
| `unlock.needs_challenge` | 531 | `unlock_start.rs:52` |
| `unlock.step_fallback` | 570 | `setup/rule_view.rs:176`, `actions/undo_step.rs:70` |
| `errors.by_voice_limits` | 729 | `seal_gate/mod.rs:99` |

`undo.refused` (448) also repeats `step_fallback`. No Rust code says "Leko app".

**Card plan.** Reuse `card_shell::compose()`, `bar()` and `kv_row()`. Add a `View` variant with arms in `inline_rules/mod.rs` `read`/`scene`/`click`/`report`, modeled on `delete_card.rs`. These pieces are missing:
- a progress-bar piece and a ticking timer;
- a clock icon;
- a text-entry hit;
- a masked composer mirror and a paste guard (`footer/type_field.rs`).

## 3. Quick-add current site

- **Protected.** `src/blocker-extension/**` is protected by these:
  - `voice_rs/tests/guardrails.rs:48-61` and `daemon/tests/guardrails.rs:49-65`;
  - a sha256 over 26 files, `PROTECTED_DIGEST`, in `cli/tests/guardrails.rs:68`;
  - more lists in `capability_lock/main.rs:86`, `word_checks.rs:333`, `site_candidates/main.rs:207` and `glide/tests/guardrails.rs`;
  - `CLAUDE.md:10` and `AGENTS.md:10`.
- **Not protected there.** `core/tests/capability_lock.rs` and `teacher_policy.toml` don't list it.
- **Manifest.** MV3 with a background service worker only. It has no `action` or popup. Permissions are `activeTab`, `alarms`, DNR, `nativeMessaging`, `storage`, `tabs` and `webNavigation`.
- **Adding a popup would take:** your approval, narrowed guard lists in 3 test crates, a new digest, prose edits, and a reload in the browser.
- **Voice today.** "this tab" works only at `pick_site` in a new-rule flow (`maeve.toml:1076-1081`). Its source is the `evaluations.jsonl` tail (`candidates/history_tail.rs`), not AppleScript. Adding sites to an existing rule exists (`Edit::Sites`, `read_edit.rs:145`), but "this tab" isn't understood there.
- **Missing.** Two one-shot phrases have no start intent: "Add this site to <Rule>" and "Block this tab for an hour". This is a guess from the code; I didn't run them.

## 4. Caps and queue split

- **Check passes.** No file is over 349 lines and no folder holds more than 8 files (`check_structure.py` exit 0).
- **Files at or near the cap:**
  - 349 lines: `word_checks.rs` and `ui/src/native/card_flow.rs`.
  - 348 lines: `voice_rs/src/main.rs`, which is pinned at 348 by `word_checks.rs:318`.
  - 346 lines: `actions/turn_steps.rs`, `footer/mode.rs` and `thumb_row.rs`.
  - 343 lines: `replies.rs`.
  - 341 lines: `daemon/src/evaluate.rs`.
- **Fixed counts.** `voice_rs/src` has exactly 8 files, and `word_checks.rs:314` checks that number, so new code goes into subfolders.
- **Split first.** Split `word_checks.rs` into `word_checks/{approved_sentences,reply_text,layout_rules}.rs` before anything else; this is a tests-only change.
- **Recommendation: two queues.** 2A changes data and plumbing with low risk. 2B touches seal and pass safety plus secure input, so it deserves its own sign-off.
  - **Wave 2A, 3 contracts:** `usage-day-store` (includes the `word_checks` split), `usage-qa-and-card`, `quick-add-this-tab`.
  - **Wave 2B, 3 contracts:** `seal-and-pass-creation`, `pass-earning-cards`, `seal-unlock-cards`.

## Decisions (one recommended default each)
- **D1 store:** add `usage-days/YYYY-MM-DD.json` in Application Support. It holds seconds and sessions per bundle id and per domain, is kept for 35 days, and is flushed every 60 s or when the front target changes. Don't use SQLite.
- **D2:** leave the per-rule enforcement counters as they are. Per-target totals feed only Q&A and the card.
- **D3 site source:** the daemon keeps the last evaluated domain and its time in memory and exposes it on `/api/active-site`. Enforce and quick-add read that instead of scanning `evaluations.jsonl`. Rotate `evaluations.jsonl` at 5 MB. No extension change.
- **D4 idle:** write usage-state only when it changed, at most once every 30 s, with an fsync at rollover.
- **D5 Q&A:** three deterministic intents, spent(target, period), top(period) and left(rule), with no teacher call.
- **D6 card:** a `usage_card` payload modeled on `rules_table`, showing Today / 7 Days bars, the top 5 rows and a bar for each limit. On archive it collapses to "Showed today's usage."
- **D7 creation:** voice can create all 9 non-default seals, from both review and Edit Rule:
  - adding a seal or pass is always allowed;
  - removing one stays gated;
  - a CustomVerifier command is typed in the composer and shown on the confirm card.
- **D8 passes:**
  - Countdown pass: a live `mm:ss` card.
  - Typing pass: an exact-passage card with paste blocked; core's speed floor stays the real guard.
  - CustomVerifier pass: runs in the card.
  - MentalPass: the user types an answer to "why do you need this?" of at least 12 words, then waits 60 s. This adds a new core check.
  - PhysicalPass: stays Wave 3/4, with the wording "needs your phone".
- **D9 password:** typed only, never by voice. The card shows `•` dots, the password is never logged or sent to the teacher, and the existing 5-try lock is kept.
- **D10 wording:** rewrite the 5 keys (and `undo.refused`) to open the matching card, with no "Leko app" text left. A test asserts that.
- **D11 quick-add:** add one-shot voice/pill start intents for "Add this site to <Rule>" and "Block this tab for <time>". Defer the extension popup to Wave 3 so the protected digest stays closed.
- **D12 disk:** only 8.1 GB is free, so each queue needs `--min-free-mb 5000`, `CARGO_BUILD_JOBS=2`, and the isolated target folder deleted at the end.
