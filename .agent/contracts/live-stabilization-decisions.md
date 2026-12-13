# live-stabilization-gated — decision page

Queue `live-stabilization-gated`, built in this order:
1. `footer-questions-and-app-discovery` (15 criteria): Bugs 1, 2, 3, 5, 11, 12 and "open question first".
2. `flywheel-catalog-and-wording` (16 criteria): Bugs 4, 6, 7, 8, 9 and 10, plus the spec hash.

Source: `/tmp/teacher-flywheel-live-audit.md`. Nothing is built until you type `/contract queue open live-stabilization-gated`.

The criteria are word for word the ones in the dropped `live-stabilization` queue. Only the contract names, C1 D7 and C2 D9 changed, so every new file passes the plan gate. The old queue name and contract names can't be reused, because the tool refuses names already taken.

## Plan-gate check (run against the gate's own rule code)
Every new code and test file in both contracts was run through the plan gate's `namingProblems` and `featureFolderProblems` with the new contract name as its Feature: 17 paths, 0 problems.
- `ui/src/native/footer/chevron_row.rs` (the path you asked for) fails rule R4: `ui/src/native/footer/` already holds 8 code files, because the gate counts `mod.rs`. The chevron file therefore stays at `ui/src/native/footer/app_discovery/chevron_row.rs`. That passes once the contract name contains "discovery".
- C2's planned `app_catalog/bundle_filter.rs` fails R4 the same way (`app_catalog/` is 8 of 8). It also fails `term_help/app_answer.rs` on R5 and on the `dialogue_spec` new-code folder list. Both now go into existing files (C2 D9).
- The only new code files left are:
  - `voice_rs/src/conversation/footer/target_kind.rs` and `stale_pick.rs` (already written)
  - `ui/src/native/footer/app_discovery/chevron_row.rs`
  - `voice_rs/src/teacher/flywheel/rating_notes.rs`
- Test files sit in test folders, which the gate exempts.

## Bug 12 check (read-only, done)
- There is no code gap. A `before_route` reply speaks and returns its speech the same way router replies do (`voice_rs/src/replies.rs:173-176`).
- Each presence turn logged `footer ignored: no node`. That line only runs after the reply card has passed every drop guard (`ui/src/native/controller.rs:264-276`).
- C1 AC-015 adds a regression test only.

## Choices (one recommended answer each)

| # | Choice | Recommended |
|---|---|---|
| F-D1 | How long an open question with buttons lasts | 900 s (15 min); other context stays 50 s |
| F-D2 | How stale buttons disappear | The footer carries `ttl_s` and the pill clears the buttons. The voice side also sends the empty footer when it finds a question expired. |
| F-D3 | Which nodes replay a late click | `replay = true` on `ask_term`, `ask_target_kind`, `ask_app_kind`, `ask_website_kind` and `ask_device_action`. Any other late click gets "That offer timed out…" and an empty footer. |
| F-D4 | When chevrons show | More than 4 options, or 3–4 options whose chips don't fit |
| F-D5 | "What targets do I have?" with no question open | Lists the targets of your current rules. "What can I pick" lists the 3 kinds and opens the question. |
| F-D6 | Node names | The real names `ask_app_kind` / `ask_website_kind` |
| T-D1 | Which apps are filtered out | `LSUIElement` / `LSBackgroundOnly`, apps nested inside other apps, and system service paths |
| T-D2 | Catalog save race | A unique temp name per save, plus one in-flight flag for background refresh |
| T-D3 | A note that arrives after grading | Queue a new `rated_note` row; graded rows are never rewritten |
| T-D4 | Grader entries from a thumbs-down | Saved `pending`, never auto-live, never `abstain` |
| T-D5 | Unique turn ids | Continue from the highest id in `decision_log.jsonl` and `rated_seen` |
| T-D6 | App wording | "the application Vivaldi"; duplicate shown names get " (2)" |
| T-D7 | New capability line | "I can block apps, websites or the whole device for a set time or on a schedule, seal a rule so it can't be turned off early, and check or list your rules." |

## Work already done (kept, 0 lost)
- The dropped contract 1 build is still on branch `feat/live-stabilization`. A copy is in `/tmp/live-stab-c1-wip/`:
  - `tracked.patch`: 26 files
  - `untracked.tgz`: 8 new files
  - `active-plan.patch`
- After you re-open, the helper:
  - moves the inline `chevron_row` module from `app_discovery/mod.rs` into `app_discovery/chevron_row.rs`
  - points the 3 existing plan entries at the new contract name
  - runs the tests.

## Guardrails for the run
- Helpers change source and test files only with the file-edit tools. They never use `sed -i`, `perl -i`, shell redirection or scripts.
- C1's test run leaves out 2 old pill guard tests: `ui/src/native/thread/reply_thumbs/reply_notes.rs` and `ui/src/native/thread/reply_thumbs/thumb_row.rs`. Each asserts that the branch changed nothing under `voice_rs` or `daemon` compared with `main`. They are branch-scope guards, not functional regressions, and pass on `main`.

## File caps (measured before the build)
- `voice_rs/src/main.rs` (348) and `voice_rs/src/replies.rs` (341) get 0 new lines.
- `ui/src/native/footer/layout.rs` (328, now 335) and `mode.rs` (320, now 326) get at most 15 new lines each.

## Spec hash
- C1 already moved `spec_version` to `2026.12.2`.
- C2 updates the dialogue hash and `spec_version` again (AC-016). Learned entries saved under an old version go stale.

## After merging to `main` (by hand, not part of the build)
1. Back up the live `learned_playbook.toml`. Then remove the 5 `teacher.*` entries (`66e93a7c`, `381c6126`, `96828c76`, `15aa36d8`, `44bb7629`) and keep every `seed.*` entry.
2. Refresh `maeve-dialogue.toml` from the repo.
3. Delete `app-catalog.json` so it is rebuilt with the filter.
4. Rebuild and restart the release binaries, then check service status and health.

## Risks
- The on-screen chevron test (C1 AC-014) needs your hands off the keyboard and mouse for about 2 minutes. It runs once, at the end of C1.
- A late "Specific Apps" click after a long pause starts a fresh draft; it does not resume an older one.
