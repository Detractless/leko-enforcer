# Contract: canvas-window-shell

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.

## Goal
Leko opens as a native Mac window that shows the rule canvas, with no chat, voice or model picker. The canvas saves itself through a small Rust bridge, and a finished rule can be handed to the real blocker through the same seal check as every other change. The command line tool and the window run with no dependency on the voice program.

## Domains
Domains: ui, data
Verify-Timeout: 1800

## Acceptance criteria
- AC-001: `leko` and the canvas window build with no path, file or crate dependency on `voice_rs`. The wording file, the app catalog, seal-checked saving and the Pomodoro start live in `core`.
  - evidence: `canvas/tests/voice_free.rs "core_cli_and_canvas_never_reach_into_the_voice_folder"`
  - breaker: core still compiles in a file from the voice folder, so deleting that folder breaks the blocker.
- AC-002: A change to the rules file holds one lock from reading to saving. Two writers at the same time both keep their change, and a stuck writer gives an error after a short wait instead of a hang.
  - evidence: `core/tests/rules_lock.rs "two_writers_at_once_both_keep_their_change"`
  - breaker: the blocker lands a delayed edit from an old copy and wipes out a rule saved a moment earlier.
- AC-003: The blocker rereads the rules inside the lock before it lands a delayed edit.
  - evidence: `cli/tests/queued_edit_lock.rs "a_rule_saved_during_the_tick_survives_a_landing_edit"`
  - breaker: a rule saved between the read and the landing disappears.
- AC-004: The 30-second warning before an unprotected browser closes appears as a native Mac notification sent by the blocker, once per countdown, with the shared wording.
  - evidence: `cli/tests/closing_notice.rs "a_countdown_sends_one_notification_with_the_shared_wording"`
  - breaker: the browser closes with no warning once the voice program is gone, or the warning repeats every second.
- AC-005: The page has no chat dock, message box, microphone, model picker or drafting code, and no web address is called.
  - evidence: `canvas/tests/page_files.rs "the_page_has_no_chat_voice_or_model_parts"`
  - breaker: a leftover piece of the dock throws an error at start-up or still calls a model.
- AC-006: Fonts, the background picture and the icon shapes are separate files. Every page, style and script file is at most 349 lines, with at most 8 per folder, and no script or style holds embedded picture or font data.
  - evidence: `canvas/tests/page_files.rs "page_files_are_small_and_hold_no_embedded_data"`
  - breaker: a style file still holds a font as a block of text.
- AC-007: Icon buttons with names and tooltips give Undo, Redo, New rule and templates, Import and export, and Settings with the time style. Undo and Redo are greyed out when there is nothing to undo or redo. Each works from the keyboard.
  - evidence: `canvas/tests/window_opens.rs "the_window_opens_with_no_page_errors_and_every_button_works"`
  - breaker: a control that was only in the dock menu can no longer be reached.
- AC-008: The window opens the page with no page error. In `--dev` mode a saved HTML, CSS or JS file shows within 2 seconds with no Rust build.
  - evidence: `canvas/tests/live_reload.rs "a_saved_page_file_is_noticed_and_other_files_are_not"`
  - breaker: a changed script needs a rebuild before it shows.
- AC-009: The page can only send a fixed list of named requests to Rust. It cannot name a file path, leave the local page or load anything from the web.
  - evidence: `canvas/tests/window_requests.rs "unknown_requests_and_file_paths_are_refused"`
  - breaker: the page asks for a path and reads or writes the rules file directly.
- AC-010: The canvas is saved whole or not at all to its own file. A missing file starts fresh, and a broken file is kept, reported on screen and never overwritten.
  - evidence: `canvas/tests/workspace_file.rs "a_broken_canvas_file_is_kept_and_reported"`
  - breaker: a cut-off file is replaced by an empty canvas and the user loses their rules.
- AC-011: A finished rule made only of supported parts reaches the blocker's rules file when the user presses the button in Rule Details. A changed rule goes through the seal check, and a refusal changes nothing and says why.
  - evidence: `canvas/tests/rule_publishing.rs "a_sealed_rule_refuses_a_weaker_change_and_keeps_the_old_one"`
  - breaker: the canvas swaps a sealed rule for an easier one.
- AC-012: A rule that uses a part the blocker cannot carry out stays on the canvas, is not handed over, and shows a note that names each such part.
  - evidence: `canvas/tests/rule_translation.rs "each_canvas_only_part_is_named_and_the_rule_is_not_handed_over"`
  - breaker: the part is dropped in silence and the user believes it works.
- AC-013: App fields suggest the apps installed on this Mac, and a picked app is saved to the rule by its real app id.
  - evidence: `canvas/tests/rule_translation.rs "an_installed_app_becomes_its_app_id_and_an_unknown_app_is_named"`
  - breaker: an app name is saved as plain text, so the blocker never matches it.
- AC-014: Rule Details shows the live state of a handed-over rule and its remaining time or sessions, from the same calculation the command line tool uses.
  - evidence: `canvas/tests/rule_status.rs "the_time_left_matches_the_shared_countdown"`
  - breaker: the window shows a full allowance after the time is used up.
- AC-015: The whole workspace builds with 0 warnings and its tests pass. The old voice and pill crates stay and still build.
  - evidence: `canvas/tests/voice_free.rs "the_old_crates_are_still_in_the_workspace"`
  - breaker: moving the shared code breaks the old programs before they are retired.

## Checklist coverage
- UI-1 -> criterion:AC-010
- UI-2 -> criterion:AC-007
- UI-3 -> criterion:AC-007
- DATA-1 -> criterion:AC-010
- DATA-2 -> criterion:AC-010
- DATA-3 -> criterion:AC-010

## Edge cases
- An empty canvas on the first start: the page opens as it does today -> AC-010
- Another program holds the lock too long: the window says the rule was not saved, and the blocker tries again on its next check -> AC-002
- A rule is deleted on the canvas while the blocker enforces it: the seal check decides first, and a refusal keeps it on the canvas -> AC-011
- The page asks for something not on the list, or sends broken text -> AC-009
- A rule names an app that is not installed -> AC-013
- The page is open in a normal browser with no Rust behind it: it still draws and keeps its own copy -> AC-008

## Out of scope
- Deleting the old voice and pill crates, installing anything, or restarting the background programs.
- Making the blocker carry out the canvas-only parts.
- Showing rules on the canvas that were made elsewhere, or changing them.
- Changes to the browser extension or the website judge.

## Decisions
- New code goes in `core/src/seal_gate/` | the seal-checked saving needs one shared home | REVERSIBLE
- New code goes in `canvas/src/rule_translation/` | turning canvas parts into rules is its own job | REVERSIBLE
- New code goes in `cli/src/browser_guard/` | the blocker that closes the browser also sends the warning | REVERSIBLE
- New code goes in `canvas/ui/assets/` and `canvas/ui/styles/` | pictures, fonts, icon shapes and styles are apart from the scripts | REVERSIBLE
- New code goes in `canvas/ui/scripts/parts/`, `canvas/ui/scripts/workspace/`, `canvas/ui/scripts/drawing/`, `canvas/ui/scripts/details/`, `canvas/ui/scripts/canvas/`, `canvas/ui/scripts/controls/` and `canvas/ui/scripts/window/` | the 8 files per folder limit | REVERSIBLE
- The canvas file is split once by an exact-copy script run from the scratch folder and checked against the original | retyping 2,400 lines by hand risks small mistakes in the look and behavior | REVERSIBLE
- Plain ordered scripts with no build step or framework | an edit shows at once | REVERSIBLE
- `wry` with `tao` for the window | it is the small web view under Tauri, without the rest of Tauri | REVERSIBLE
- A rule starts being enforced only when the user presses the button in Rule Details | templates and half-made rules must never close apps by themselves | REVERSIBLE
- `--dev` uses a practice folder inside `target/` | trying the page never touches the live rules | REVERSIBLE
