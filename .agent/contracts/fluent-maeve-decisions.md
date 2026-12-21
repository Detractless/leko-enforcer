# fluent-maeve: one decision page

Date: 2026-12-10. Queue made with `queue new fluent-maeve ... --min-free-mb 5000`, status draft. Not approved, no branch made, zero `src/` edits. `main` is at `30292d7`.

Drafts in this folder, in build order (67 criteria in all):

1. `glide-v3-standalone-asset.md` (14 criteria)
2. `glide-layer-bench-and-routing.md` (14 criteria)
3. `setup-aware-dialogue-and-actions.md` (20 criteria)
4. `term-help-and-pill-tooltips.md` (19 criteria)

## Step 1 results

| Check | Result |
| --- | --- |
| Temporary binary backups | Deleted `target/live-backup-gen1/` (21 MB) |
| Old `kroko-asr-xl-en-offline/` folder (150 MB) | Kept. `main` still points at it: `cli/src/daily_driver/mod.rs:96-98`, used by `launch_agents.rs:127`. The fix is criterion AC-011 of contract 1; delete the folder after the queue merges |
| `glide-0.4b-fp16.glidem` | Untouched |
| `leko-pill` memory | `phys_footprint` 18 MB, peak 22 MB. This is over the 12 MB you expected, so that check did not pass |
| `leko-pill` child processes | 0, and 0 WebKit helpers |
| Live services | daemon, enforcer and pill all running on `30292d7` |
| Free SSD | 9,381 MB |

## Findings that read differently in the code

| Your finding | What the code shows |
| --- | --- |
| 2: all help turns get "Take a breath" | Only turns that end as `conversation_or_help` get it. The other help turns end as an unsupported or "didn't catch that" reply. The cause is the same (the sub-label is dropped), so the fix is unchanged |
| 4: no Yes or No route at all | Block drafts already have a working Yes and No (`dialog/block_step.rs:20-21,78-92`). The generic `pending_action` has none and never expires. Contract 3 replaces both with one frame |
| 7: `seal_gate` never checks if the rule exists or is sealed | It does check both (`gated_change.rs:29-31`). What is missing is a useful reply: no offer when there is no rule, no unlock step when it is sealed |
| 8: history drops the scores | Not measured anywhere in the repo today; the tests use mock routers. Contract 2 measures it first (the baseline) and then fixes it |
| 9: the router test skips | Confirmed. Its 5 case files are not on this Mac and were never tracked, so the old 328-row scores cannot be rerun |

New risk found while reading: `voice_rs/src/replies.rs:238` skips the check when a pending action exists and runs the next sentence as the command, and `seal_gate/mod.rs:128,151` can then save a rule for the made-up site `distracting.example`. Contract 3 closes both (AC-012, AC-013).

## Queue-level choices

| # | Choice | Recommended |
| --- | --- | --- |
| Q1 | Branch | Make `feat/fluent-maeve` from `main` right before `queue open` |
| Q2 | Test command per contract | Targeted `cargo test --release --locked --jobs 2` lines for the test files each contract names, with `Verify-Timeout: 1800` on all four |
| Q3 | Disk | Keep the 5,000 MB floor (9,381 MB free now) |
| Q4 | Live swap | Nothing in the queue touches live binaries, the live model folder or `main`. Merge, swap and the FP16 delete are one step you approve after `[queue ready-to-merge]` |
| Q5 | Where real-model tests find the model | `LEKO_GLIDE_Q8_GATES_DIR` pointing at `target/glide-lab-model/` (843 MB, kept from the last queue, already holds a v3 file). Tests build their own folder in a temporary place with links |
| Q6 | Model speed | No speed or memory gate on any model, in any contract. Times are printed as information only |
| Q7 | File size cap | 349 lines, not 350: the repo's own guard tests fail a file at 350 lines |
| Q8 | On-screen pill tests | Run once, in contract 4's closing run only (about 5 minutes of flashing windows). I tell you right before |

## Contract 1: glide-v3-standalone-asset (14 criteria)

| # | Choice | Recommended |
| --- | --- | --- |
| 1a | Keep `manifest.json` required? | Yes. It still guards the tokenizer and decision config; only its FP16 entry stops being needed when a v3 file is there |
| 1b | Must the manifest list the q8 file? | No. Checked when listed, header and length checks when not, so today's live folder works with no repack |
| 1c | `glide-cpu-bench manifest` on a v3-only folder | Accept it and list the q8 file; `selected_variant` stays `msi_fp16` |
| 1d | Warm-up file | One shared function picks the file the loader will open; daemon and voice both use it |
| 1e | Kroko LaunchAgent path bug | Fix it here (AC-011). Without it the next `leko agent install` breaks dictation |
| 1f | Start-up errors from the worker | Pass them to the daemon and voice logs. A silent failure is how this bug hid |
| 1g | Older real-model tests that open the live folder when no variable is set | Leave them for a follow-up; this contract only promises its own tests stay out |

## Contract 2: glide-layer-bench-and-routing (14 criteria)

| # | Choice | Recommended |
| --- | --- | --- |
| 2a | Old `pass_k_parity.rs` | Remove it and replace it with the tracked benchmark; its data is gone |
| 2b | Where the benchmark finds a model | The variable, then the lab folder, then the live folder through links in a temporary folder (read only, nothing written there). No model anywhere prints a loud "NOT RUN" line |
| 2c | Pass limits | 90 percent overall, 80 percent per slice and on 30 or more held-out cases, zero false-positive changes, never below the baseline |
| 2d | "Healthy margin" for the 12 anchor phrases | Winning probability 0.60 or more, lead 0.20 or more (the router's own "unsure" line) |
| 2e | "Turn off X" | Routes to `change_state` with `edit_rule`; no new label |
| 2f | Focus help against urges | One new Tier 2C label, `practical_focus_help`; `coaching_or_venting` stays for urges |
| 2g | Stage 0 | One extra model call, only when something is pending, fed a summary of 160 characters at most. Unsure counts as a new topic |
| 2h | Exact Yes, No and length parsers | Stay in front of Stage 0, with no model call |
| 2i | The last queue's promise that history goes to the router | Withdrawn for the raw log only. "An empty history routes exactly like today" still passes; tests that assert the raw log are rewritten and named in the report |

Risk to know: 2c and 2d are real limits on a small model. If the descriptions cannot reach them, the queue stops there and I report the measured numbers instead of lowering the bar.

## Contract 3: setup-aware-dialogue-and-actions (20 criteria)

| # | Choice | Recommended |
| --- | --- | --- |
| 3a | How the snapshot stays under 1 ms | Kept in memory, refreshed when a file's change time moves; apps scanned at start and at thread open, never inside a turn |
| 3b | Which apps count as installed | `.app` folders in `/Applications` and `~/Applications`, saved by bundle id |
| 3c | A block with no length | One question: "For how long, or until you turn it off?" Never a silent endless block |
| 3d | A name that is both an app and a site (Discord) | Always ask app, website or both; "both" makes two rules |
| 3e | What "seal that" uses | An active schedule seal for a timed block; a 10 minute countdown seal offered by name for an always-on rule |
| 3f | What asks first | Tightening never asks. Sealing and deleting always ask and name the stakes |
| 3g | "Undo that" | Restores the saved earlier form, goes through the seal check, only inside the same thread, no extra question |
| 3h | Old `pending_action` and `active_draft` | Replaced by the one frame, not kept next to it |
| 3i | Scope | One-time lengths, always-on rules, sites, sections, packs, custom rules and apps. Routines, Pomodoro edits and pass requests by voice stay as they are today |

## Contract 4: term-help-and-pill-tooltips (19 criteria)

| # | Choice | Recommended |
| --- | --- | --- |
| 4a | Where the seven definitions live | One tracked file, `docs/vocab/leko-terms.json`, built into both voice and the pill |
| 4b | Who finds the terms in a reply | The pill, from the reply text; the message format between voice and pill does not change |
| 4c | Tooltip timing | Shows at once, no delay timer |
| 4d | Tooltip window | Its own tiny click-through panel, so the pill and card never move |
| 4e | "0 ms idle CPU" | Checked with the existing gate (at most 30 ms in 30 s) plus a ban on new timers; macOS never reports a true zero |
| 4f | Memory limit | The existing fresh-pill limits: 12 MB idle, 14 MB after use |
| 4g | The live pill's 18 MB | Not fixed here. Recommended follow-up: one check that a long-running pill returns to 12 MB, and a fix if it does not |
| 4h | Which words are underlined | The seven terms and their plurals only, whole words, in Maeve's finished replies only ("sealed" and "passport" are not) |
| 4i | A craving on a blocked site | Calm reply that names the block and the time left; never an offer to loosen it |

## To approve

Type: `/contract queue open fluent-maeve` with your go-ahead words. To change a recommended answer, name its number (for example "2c: 85 percent") before you open the queue.
