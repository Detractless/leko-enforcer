# Report: pill-thread-and-corner-menu

Date: 2026-12-10. Branch `feat/pill-thread-and-corner-menu`, saved online as `a20a9da` (44 files, 2873 lines added, 454 removed). Not merged into `main` (`bfbca73`). The 6 live binaries were not changed.

## Measured numbers (final code)

| What | Limit | Measured |
|---|---|---|
| Memory at rest (`phys_footprint`) | 12 MB | 6.80 MB |
| Memory after 30 threads of 12 turns | 14 MB | 9.31 MB |
| CPU at rest | 30 ms in 30 s | 0 ms in 30 s |
| Helper and child processes | 0 | 0 |
| Timer left after the card closes (`next_wake`) | none | none |
| Pill drift while the thread and menu change | 0 px | 0 px |
| Free SSD | 5,000 MB or more | 6,176 MB |

## Test runs (final code)

| Run | Result |
|---|---|
| Rust: `leko-core`, `leko-cli`, `leko-daemon` | all passed, 0 failed |
| Rust: `leko-voice` (17 test groups) | 72 passed, 0 failed, 7 ignored (old, need a real microphone or model) |
| Rust: `leko-pill` | 38 passed, 0 failed |
| Rust: `leko-glide` guardrails | 7 passed, 0 failed |
| UI: all files in `tests/ui` | 20 of 20 files passed (4 new ones included) |
| Break-it checks | 7 of 7 planted bugs were caught |
| Contract check (files only) | 24 of 24 criteria have evidence |

## The 24 criteria

| ID | What it proves | Test file | Result |
|---|---|---|---|
| AC-001 | One twin capsule, hairline divider, no header text | `pill-native-corner-menu` | pass |
| AC-002 | Each half lights up alone, hand cursor, dark and light | `pill-native-corner-menu` | pass |
| AC-003 | Menu inside the card, exactly 3 rows, pill does not move | `pill-native-corner-menu` | pass |
| AC-004 | Outside click and Esc close only the menu | `pill-native-corner-menu` | pass |
| AC-005 | Mute voice silences at once, row flips to Unmute | `pill-native-corner-menu` | pass |
| AC-006 | Muted reply shows text, plays nothing, lets the wake tone go | `muted_reply.rs` | pass |
| AC-007 | Mute choice saved safely, a bad config is never overwritten | `conversation/main.rs` | pass |
| AC-008 | Copy last reply puts the whole newest reply on the clipboard | `pill-native-corner-menu` | pass |
| AC-009 | Move pill closes the thread and starts move mode | `pill-native-corner-menu` | pass |
| AC-010 | A follow-up keeps earlier bubbles and adds new ones below | `pill-native-thread` | pass |
| AC-011 | Thread glides to the newest message and follows the reply | `pill-native-thread` | pass |
| AC-012 | Overflow fades top and bottom, never a scrollbar | `pill-native-thread` | pass |
| AC-013 | No bubble passes under the corner capsule | `pill-native-thread` | pass |
| AC-014 | 12 turns kept, closing frees them all | `pill-native-thread` | pass |
| AC-015 | Hold before any reply text cancels and starts fresh | `pill-native-hold-rule` | pass |
| AC-016 | Hold with reply text on screen silences and continues | `pill-native-hold-rule` | pass |
| AC-017 | Hold during a follow-up's thinking drops only that follow-up | `pill-native-hold-rule` | pass |
| AC-018 | Quick tap, close half and idle timeout all close and reset | `pill-native-hold-rule` | pass |
| AC-019 | Context kept after hush, empty after stop, tap or close | `conversation/main.rs` | pass |
| AC-020 | Hush then press keeps one wake tone, a tap leaves none | `muted_reply.rs` | pass |
| AC-021 | Memory at most 12 MB idle, 14 MB after 30 threads | `pill-native-thread-limits` | pass |
| AC-022 | No timer left after close, resting pill stays quiet | `pill-native-thread-limits` | pass |
| AC-023 | Pill stays on its exact spot | `pill-native-thread-limits` | pass |
| AC-024 | Size, folder, dash and protected path rules | `voice_rs/tests/guardrails.rs` | pass |

## Your two edge cases

- Follow-up thinking cancel: the pill sends `hush` then `ptt_start`, never `stop`. The voice service keeps a turn number beside the conversation number, so the dropped follow-up's late answer is thrown away and the earlier context stays. Three extra replays cover a repeated question, a very short hold and a late reply.
- Outside click: the watcher only observes, so it cannot take a click away from another app. It is installed when the card or menu opens and removed the moment they close. At rest there is no watcher and no timer.

## Break-it checks (each planted bug made a test fail)

1. Follow-up hold sends `stop` instead of `hush`.
2. The "cancelled" flag never clears.
3. A late reply after a short hold is shown.
4. The outside watcher is always on.
5. The outside watcher is never removed.
6. An empty answer keeps the waiting bubble.
7. Closing the card sends no `thread_end`.

## Bugs found in my own review and fixed

- Asking the same follow-up again after a cancel was dropped forever.
- A click in another app no longer ended keyboard move.
- A mute click in the middle of speech did not let the wake tone go.
- An empty answer left a "Thinking" bubble stuck for 30 s.
- Muting mid speech never restarted the 30 s idle close.

## Things you should know (said plainly)

1. The contract check with `--run` did not pass. The tool stops any test command after 120 s, and the memory and CPU test alone needs about 130 s. The same tests passed when run directly (logs kept in the scratch folder). The files-only check shows 24 of 24.
2. The on-screen tests ran 3 times, not in a loop: the full run, one rerun to read the memory numbers, and the contract check. I stopped the third one when you asked. No more on-screen tests are needed.
3. The outside-click watcher also runs while keyboard move is waiting, which is a little wider than "only while the card or menu is open". Without it a click elsewhere would not end keyboard move. It is one clause in `ui/src/native/app.rs` and has no test.
4. A real click in another app is not simulated in tests. The tests measure that the watcher exists only while open and that the window lets clicks through.
5. Block handoff and guard warnings are still spoken while muted. Only replies are muted.
6. If `pill-config.json` is missing, a mute click is kept in memory only and no file is made.
7. Before opening the contract, `contractctl open` refused once for tag format. I fixed the format only and retried once. I also wrote your two edge cases into AC-017, AC-018, AC-019 and AC-022 before it was locked.
8. 721 MB of unused build folders were deleted as you approved.
9. Files close to the 350 line limit, worth splitting later: `ui/src/native/card_flow.rs` 349, `tests/ui/test-pill-states.mjs` 349, `voice_rs/src/main.rs` 348, `ui/src/native/controller.rs` 345, `ui/src/native/app.rs` 341.
10. What Maeve understands is unchanged (decision 1): earlier turns are not yet sent to the router.

## Untouched

`Cargo.lock`, `glide/src/msi/`, `src/blocker-extension/`, `~/Projects/msi-kroko-stt`, the Speed Lab folders, and all 6 live binaries (sums match: `ee91f046`, `95543ba5`, `1d79f87c`, `96804227`, `6c0bb52f`, `e150e170`).
