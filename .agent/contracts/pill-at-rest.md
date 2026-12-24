# Contract: pill-at-rest

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. This contract is piece 1 of 3 in the queue `leko-pill`; the queue is opened with `/contract queue open leko-pill`.

## Goal
At rest the app is one small pill, 60 by 24 points, that says "Leko". It replaces the robot. It never changes under the pointer, holding it never listens, a click opens the bar and a drag moves it.

## Domains
Domains: ui
Verify-Timeout: 1800

## Acceptance criteria

### The look
- AC-001: At rest the app draws one pill 60 points wide and 24 points high with round ends (corner 12), a 1 point edge and the word "Leko" in 12 point semibold, centred, with at least 8 points of room on each side of the word, and it draws nothing else: no robot, no dash, no bars.
  - evidence: ui/src/native/rest_pill/pill_draw.rs "the_pill_is_sixty_by_twenty_four_with_round_ends_and_the_word_leko"
  - breaker: The old 54 by 16 pill with a dash comes back, or the word is cut off at the round ends.
- AC-002: The pill wears the bar's own colors: fill 0x11, edge 0x44 and word 0xF2 in the dark theme, fill 0xF0, edge 0xB0 and word 0x14 in the light theme, and a change of theme repaints it.
  - evidence: ui/src/native/rest_pill/pill_draw.rs "the_pill_wears_the_bars_fill_edge_and_word_colors_in_dark_and_light"
  - breaker: The pill stays dark after the theme is set to light, so it does not match the bar it opens into.
- AC-003: The picture made with no screen shows, in the dark and the light theme, a painted shape 60 by 24 points (within 1 point), upright, with every pixel a neutral gray.
  - evidence: ui/src/pill_probes/pill_scenes.rs "the_resting_picture_is_a_gray_pill_of_sixty_by_twenty_four_in_dark_and_light"
  - breaker: The robot's colors are still painted, or the pill is drawn upside down or at the robot's 74 by 97 size.
- AC-004: The pill is 60 by 24 with the word "Leko" in every state the app has (idle, timer, held, listening, thinking, speaking, stopped, a rule that is on, error); the old sizes 54 by 16, 72 by 24, 68 by 24, 92 by 28, 112 by 30 and 82 by 28, the dash, the bars and the state labels are gone.
  - evidence: ui/src/native/rest_pill/pill_press_tests.rs "the_pill_is_the_same_size_with_the_same_word_in_every_state"
  - breaker: A rule that is on grows the pill to 92 by 28 with a label, as the pill before the robot did.

### Pointer, hold, click and drag
- AC-005: The pointer over the pill changes nothing: the size, the colors and the word stay the same, the pointer stays a plain arrow, and no word is sent (`hover_on` and `hover_off` are gone).
  - evidence: ui/src/native/rest_pill/pill_press_tests.rs "the_pointer_over_the_pill_changes_nothing_and_sends_no_word"
  - breaker: The pill grows to 72 by 24 under the pointer, or the pointing hand is shown.
- AC-006: A press held on the pill for 50 ms, 250 ms, 1 second or 10 seconds never listens: it sends no `ptt_start`, `ptt_end` or `ptt_cancel` and the pill does not change while it is held; letting go without moving counts as one click.
  - evidence: ui/src/native/rest_pill/pill_press_tests.rs "holding_the_pill_never_listens_and_letting_go_is_one_click"
  - breaker: The old hold to talk comes back for the mouse, so a slow click starts the microphone.
- AC-007: One click on the pill opens the bar, sends no listening word, and in this piece a second click on the pill shuts the bar again as a click on the robot did.
  - evidence: ui/src/native/rest_pill/pill_press_tests.rs "a_click_on_the_pill_opens_the_bar_and_never_listens"
  - breaker: The smaller pill no longer takes the click, or two quick clicks leave the bar in the wrong state.
- AC-008: A move of 4 points or more with the button down drags the pill and opens nothing; the pill stays 6 points inside the left, right and lower screen edges and 45 points under the top, as the robot did, on the screen the pointer is on.
  - evidence: ui/src/native/rest_pill/saved_spot.rs "a_drag_moves_the_pill_keeps_it_on_screen_and_opens_nothing"
  - breaker: The edge limits still use the robot's 74 by 97 size, so the pill stops 14 points short of the right edge or can be lost under the menu bar.
- AC-009: At rest the window takes a click only on the pill itself: a click 1 point outside it goes to the app under it.
  - evidence: ui/src/native/rest_pill/pill_press_tests.rs "a_click_just_outside_the_pill_goes_to_what_is_under_it"
  - breaker: The window keeps the robot's 74 by 169 area, so an unseen patch around the pill swallows clicks.

### Listening
- AC-010: While the keyboard shortcut is held and the app listens with the bar shut, the pill turns solid (fill and word colors swapped: light pill on the dark theme, dark pill on the light theme) with the same size and word, and it turns back when listening ends; no other state changes its look.
  - evidence: ui/src/native/rest_pill/pill_draw.rs "the_pill_turns_solid_only_while_it_listens_and_keeps_its_size_and_word"
  - breaker: With the robot's glowing antenna gone nothing shows that the microphone is on, or the pill stays solid after the words are taken.

### The saved spot
- AC-011: A spot saved by the robot build (a file of 2 or 3 numbers) puts the pill so that the middle of its lower edge is where the middle of the robot's lower edge was.
  - evidence: ui/src/native/rest_pill/saved_spot.rs "a_spot_saved_by_the_robot_build_puts_the_pill_at_the_robots_lower_middle"
  - breaker: The old numbers are read as the pill's own corner, so the pill jumps up and to the left of where the robot stood.
- AC-012: A drag saves the pill's own rect as 4 numbers in `pill-position.json`, and reading that file back gives the same spot to the point; opening and shutting the bar does not write the file.
  - evidence: ui/src/native/rest_pill/saved_spot.rs "a_saved_pill_spot_reads_back_to_the_same_point"
  - breaker: Each restart moves the pill a few points because the old and new file shapes are mixed up.
- AC-013: A missing file, a broken file, a file with the wrong count of numbers or a spot on a screen that is gone puts the pill at the spot the `anchor` setting names, fully on a screen that is there.
  - evidence: ui/src/native/rest_pill/saved_spot.rs "a_missing_or_broken_spot_falls_back_to_the_anchor_setting_and_stays_on_screen"
  - breaker: A broken file stops the app at start, or the pill is placed on a screen that was unplugged.

### The robot is gone, the guards hold
- AC-014: The robot's code, picture and tests are gone and the word "robot" is in no code file under `ui/src` or `tests/ui`; the drawing-path reader that the model icons and the "Exit" icon use lives on in `ui/src/native/icon_paths/path_data.rs` and every icon test still passes.
  - evidence: voice_rs/tests/model_bar_guard/pill_rules.rs "the_robot_is_gone_and_the_icons_keep_their_path_reader"
  - breaker: Deleting the robot folder takes the path reader with it and the model icons no longer draw, or half of the robot stays as dead code.
- AC-015: Against the main version only these 13 robot paths and the one capsule file from earlier work may be gone: the 8 files of `ui/src/native/robot_art/`, `ui/assets/robot.svg` and the 4 files of `ui/tests/robot_vector/`; any other missing file fails this check and the six older checks, which all read the same one list.
  - evidence: voice_rs/tests/model_bar_guard/pill_rules.rs "only_the_approved_robot_files_are_gone_and_every_other_file_is_still_guarded"
  - breaker: The list is turned into a pattern such as "any file under ui", so a later mistake can delete a file and no check notices.
- AC-016: Every test name that the finished contracts `model-strip`, `model-choice`, `pill-probes-png` and `settings-rows` cite as evidence still exists in the file they cite.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "every_test_named_by_the_finished_bar_contracts_still_exists"
  - breaker: Moving the pill's size numbers out of the full files drops or renames a test an approved contract points to.
- AC-017: Every code file this piece adds or changes has at most 349 lines, no folder it touches holds more than 8 code files, no em dash or en dash appears in them, `Cargo.lock` gains no package, `ui/Cargo.toml` and `ui/src/native/card_flow.rs` are the same as in the main version, and nothing under the protected paths is changed.
  - evidence: voice_rs/tests/model_bar_guard/pill_rules.rs "the_pill_at_rest_keeps_every_size_folder_dash_and_protected_path_rule"
  - breaker: `app.rs` (349 lines), `controller.rs` (336) or `render_check.rs` (334) grows past the limit, or a ninth file lands in `ui/src/native/`.

## Checklist coverage
- UI-1 -> out-of-scope: the pill is one fixed shape that loads nothing, so it has no empty or loading state; its one failure, a saved spot that cannot be read, is covered by AC-013
- UI-2 -> criterion:AC-010
- UI-3 -> criterion:AC-001

## Derived checklist
Not used: this contract has Domain ui.

## Edge cases
- The saved spot file is empty, holds text that is not numbers, or holds 5 numbers -> AC-013
- The spot was saved on a second screen that is no longer plugged in -> AC-013
- The pointer moves 3 points during a click -> AC-008
- A press is held for 10 seconds and then let go -> AC-006
- The theme is changed while the pill is solid -> AC-010
- The shortcut is tapped for under 200 ms while the bar is shut -> AC-010
- A rule is on, or the app reports an error, while the bar is shut -> AC-004
- The robot build is restored from the backup after this build saved a spot -> out-of-scope: the robot build reads the 4 number file as broken and goes to its own default spot; nothing is lost and the next drag saves its own shape again
- The pill sits where the screen shows very bright or very dark content -> out-of-scope: the pill has the bar's fill and edge and no shadow, as approved in the mock-up

## Out of scope
- Where the bar opens. In this piece it still opens in its screen corner; piece 2 moves it onto the pill.
- What "Exit" does (piece 2) and the grow and shrink animation (piece 3).
- A way to open an empty bar with the keyboard alone. Holding the shortcut and speaking opens it, as today.
- A sign on the pill for a timer, a rule that is on, or an error. The robot showed none either.
- A shadow, a glow or any moving part on the pill.
- Running the on-screen suites under `tests/ui/native/`. The files that look for the robot or read the old sizes are reworked in this piece and run once at the end of the queue, only with the user's yes.
- The 5 older failures in `tests/ui/pill-web-look/test-pill-states.mjs`, the bar's 12 MB memory limit test and the other older failures.
- Joining the work into the main version and installing it over the live app. Each needs its own yes.

## Decisions
- The pill is 60 by 24 with the word "Leko", the bar's fill and edge, in dark and light | the mock-up the user approved on 2026-12-24 | REVERSIBLE
- Nothing changes under the pointer and the bar stops sending `hover_on` and `hover_off` | the user's words: "we don't want the pill to like grow when hovering over it or anything like that"; the voice service does nothing with those two words today | REVERSIBLE
- Holding the pill never listens; the keyboard shortcut still does | the user's words: "nor will you hold the pill to talk" | REVERSIBLE
- While the app listens with the bar shut the pill turns solid | approved choice 7; it replaces the antenna glow and adds no moving part | REVERSIBLE
- The robot's 13 files are deleted and stay in the saved history | approved choice 13; the count is 13 and not 12 because `ui/tests/robot_vector/` also holds one reference picture | REVERSIBLE
- The drawing-path reader moves from `ui/src/native/robot_art/path_data.rs` to a new folder `ui/src/native/icon_paths/` and is not deleted | the model icons and the "Exit" icon are drawn with it | REVERSIBLE
- The six older checks that say "no file may be deleted" read one named list of the paths that may be gone, kept in the new file `voice_rs/tests/model_bar_guard/pill_rules.rs` | deleting the robot would fail all six; a named list keeps every other file guarded, as the one capsule file was handled before | REVERSIBLE
- The finished contract `robot-vector-mascot` loses its 11 tests with the robot and its text is not edited | the thing it describes is removed on the user's word; no check reads that contract | REVERSIBLE
- The pill's code lives in a new folder `ui/src/native/rest_pill/` with `pill_sizes.rs`, `pill_draw.rs`, `saved_spot.rs` and the test file `pill_press_tests.rs` | `ui/src/native/` already holds 8 code files and `app.rs`, `controller.rs` and `move_mode.rs` are at or near 349 lines | REVERSIBLE
- The drawing layer keeps the name `capsule` | the test probes and the on-screen suites find the resting shape by that name | REVERSIBLE
- A new save writes 4 numbers (the pill's own rect); files of 2 or 3 numbers are read as robot spots | the file shape tells the two apart with no extra file | REVERSIBLE
- The limits near the screen edges stay 6 points at the sides and the foot and 45 points at the top | they are today's numbers and nobody asked to change them | REVERSIBLE
- Tests named by finished contracts keep their names and stay in the files those contracts cite | locked contracts and the cargo guard point to them | REVERSIBLE
- The new picture test goes in a new file `ui/src/pill_probes/pill_scenes.rs` | `render_check.rs` is at 334 lines | REVERSIBLE
- Proof is `cargo test --locked -p leko-pill --lib`, `cargo test --locked -p leko-voice --test model_bar_guard` and `cargo test --locked -p leko-core --test banned_words`, all into `target/ladder`, with a limit of 1800 seconds | fast tests with no screen; the on-screen suites run once at the end with the user's yes | REVERSIBLE
