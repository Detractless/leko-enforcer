# Contract: settings-rows

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. This contract is piece 1 of 4 in the queue `models-settings`; the queue is opened with `/contract queue open models-settings`.

## Goal
Holding the bar opens a Settings page with nothing in its corners: a "Mute voice" row with its switch, a line, and a red "Exit" row with an icon. "Exit" quits the bar and the voice service until the next login, and the rules services keep running.

## Domains
Domains: ui
Verify-Timeout: 1800

## Acceptance criteria

### The page
- AC-001: The Settings page shows the bold word "Settings" at the top left and nothing at the top right, then exactly these parts in order: the row "Mute voice" with its switch, a 1 point line, the row "Exit" with its icon on the left. The word "Done" and the row "Close" are gone and take no click.
  - evidence: ui/src/native/settings_pages/page_rows.rs "the_settings_page_lists_mute_voice_a_line_and_exit_and_nothing_else"
  - breaker: "Done" or "Close" is still drawn, or an unseen "Done" area still takes clicks at the top right.
- AC-002: One row list decides the rows, the page height and every click area: the page is 32 (top row) + 4 + 32 for each row + 9 for each line + 10 at the foot, which is 119 points for this piece, the card grows by 43 points over the closed bar, each row's click area is its own 32 point row, and the line takes no click.
  - evidence: ui/src/native/settings_pages/page_sizes.rs "the_page_height_and_every_click_area_come_from_the_one_row_list"
  - breaker: The row count stays written as the number 2 in four files, so a click lands on the wrong row or the last row is cut off.
- AC-003: In the dark and the light theme, the word "Exit" and its icon are red (0xFF6259 dark, 0xC4261D light) and every other pixel of the Settings page is neutral gray, with a row lit under the pointer or not.
  - evidence: ui/src/pill_probes/page_scenes.rs "the_settings_page_is_gray_except_the_red_exit_row_in_dark_and_light"
  - breaker: Red leaks into the "Mute voice" row or the title, or "Exit" is drawn gray.
- AC-004: A tap on "Mute voice" flips its switch, sends exactly one word (`mute_on` or `mute_off`) and leaves the page open.
  - evidence: ui/src/native/settings_pages/page_rows.rs "a_tap_on_mute_voice_flips_the_switch_sends_one_word_and_keeps_the_page_open"
  - breaker: Moving the row list breaks the mute switch, or the page shuts on every tap.

### Opening and shutting
- AC-005: The page shuts on a press on the bar off its rows (the title included), on a click on the thread, on a click in another app and on Esc; holding a press that shut the page does not open it again and does not start listening, and no way of shutting it opens the model list.
  - evidence: ui/src/native/settings_pages/page_stack.rs "a_press_off_the_rows_shuts_the_page_and_holding_it_does_not_open_it_again"
  - breaker: With "Done" gone the page cannot be shut with the mouse, or a long press shuts it and opens it again 550 ms later.
- AC-006: While the page shows it takes the keys: Up and Down move the lit row and skip the line, Return or Space acts on the lit row, Esc shuts the page, any other key is swallowed, and the keys go back to where they were when the page shuts.
  - evidence: ui/src/native/settings_pages/page_stack.rs "arrow_keys_move_the_lit_row_return_acts_on_it_and_esc_shuts"
  - breaker: "Exit" and "Mute voice" can only be reached with the mouse, or typed letters land in the hidden typing line.
- AC-007: The parts of the page (texts, switch, icon) are built when the page opens and dropped when it shuts, so the resting bar holds no more drawing layers than before this piece.
  - evidence: ui/src/native/settings_pages/page_layers.rs "the_page_parts_are_built_on_open_and_dropped_on_shut"
  - breaker: Every icon and row stays in memory for the life of the bar and the idle memory grows.

### Exit
- AC-008: A tap on "Exit", or Return on it, sends the one word `app_exit` exactly once, shuts the page and closes the card; a second tap or key press sends nothing more.
  - evidence: ui/src/native/settings_pages/page_rows.rs "exit_sends_app_exit_once_and_closes_the_card"
  - breaker: "Exit" still sends only `stop` and `thread_end` like the old "Close" row, or a double tap sends the word twice.
- AC-009: On `app_exit` the voice service stops the running turn, the speech and any started tool with its child processes, ends the bar, runs `launchctl bootout` on its own entry `com.leko.pill` in the user's own session as its last step and ends itself; it never names `com.leko.daemon` or `com.leko.enforcer` and never changes or removes a start-up file.
  - evidence: voice_rs/tests/app_exit/main.rs "app_exit_unloads_only_the_pill_entry_and_leaves_the_rules_services_and_every_file_alone"
  - breaker: Only the process ends, so macOS starts the app again after 10 seconds, or the rules services are unloaded with it.
- AC-010: When the unload step fails or the app was started by hand, the voice service still ends the bar and itself, with one plain line on stderr that says the unload failed.
  - evidence: voice_rs/tests/app_exit/main.rs "a_failed_unload_still_ends_the_app_and_says_so_in_one_line"
  - breaker: A failed unload leaves the voice service running with no bar, so the app looks dead but still listens.
- AC-011: "Exit" writes no file: `pill-config.json` is the same byte for byte afterwards, so the mute choice and the picked model are there at the next start.
  - evidence: voice_rs/tests/app_exit/main.rs "exit_leaves_the_settings_file_byte_for_byte"
  - breaker: Exit saves a half written settings file, or the app comes back on the wrong model.

### Record and guardrails
- AC-012: The scene key `menu` of the picture probe draws the new page, and `row0` and `row1` light "Mute voice" and "Exit".
  - evidence: ui/src/pill_probes/page_scenes.rs "scene_key_menu_draws_the_settings_page_with_each_row_lit"
  - breaker: The probe still draws the old two rows, so pictures no longer show what is installed.
- AC-013: Every test name that the finished contracts `model-strip`, `model-choice` and `pill-probes-png` cite as evidence still exists in the file they cite.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "every_test_named_by_the_finished_bar_contracts_still_exists"
  - breaker: Moving the settings code out of the full files drops or renames a test an approved contract points to.
- AC-014: Every code file this piece adds or changes has at most 349 lines, no folder it touches holds more than 8 code files, no em dash or en dash appears in them, no file is deleted, `Cargo.lock` gains no package, and nothing under the protected paths is changed.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "the_settings_rows_keep_every_size_folder_dash_and_protected_path_rule"
  - breaker: `app.rs`, `strip_layers.rs` or `main.rs` (all at 348 or 349 lines) grows past the limit.

## Checklist coverage
- UI-1 -> out-of-scope: the page has fixed rows, loads nothing and so has no empty or loading state; its one failure, a failed unload, is covered by AC-010
- UI-2 -> criterion:AC-006
- UI-3 -> criterion:AC-002

## Derived checklist
Not used: this contract has Domain ui.

## Edge cases
- "Exit" is tapped twice quickly -> AC-008
- "Exit" is tapped while a reply is being spoken or a tool is working -> AC-009
- The app was started by hand in Terminal, so macOS has nothing to unload -> AC-010
- A long press on the title while the page shows -> AC-005
- A short press (under 250 ms) on the title -> AC-005
- A key is typed while the page shows -> AC-006
- The pointer rests on the line between the rows -> AC-002
- A reply arrives while the page shows -> out-of-scope: the installed look already keeps the page open and grows the card; that is unchanged here

## Out of scope
- The "Models" row and the Models page (piece 2), downloads (piece 3) and picking a downloaded model (piece 4).
- A clickable way to start the app again after "Exit". It comes back at the next login.
- An "are you sure?" step before "Exit".
- Any change to the start-up files, the rules services or the background service.
- Running the on-screen suites under `tests/ui/native/`. The files that click "Done" or the "Close" row are reworked in this piece and run once at the end of the queue, only with the user's yes.
- The bar's 12 MB memory limit test, which already fails, and the other older failures.
- Joining the work into the main version and installing it over the live app. Each needs its own yes.

## Decisions
- "Exit" quits the bar and the voice service until the next login | approved decision 1; the user's words were that it "exits the app" | REVERSIBLE
- The voice service asks macOS to unload its own entry with `launchctl bootout` | the entry has keep-alive on and restarts the app 10 seconds after a plain end; bootout changes no file | REVERSIBLE
- The bar sends one new plain word, `app_exit`, on the path the mute and model words already use, and the one call in `voice_rs/src/main.rs` that handles those words also handles it | `main.rs` is at 348 of 349 lines and cannot take a new branch | REVERSIBLE
- The exit steps live in a new file `voice_rs/src/app_exit.rs` and take the `launchctl` command as a value, so the tests pass a stand-in script | no test may run the real `launchctl` or end the live app | REVERSIBLE
- The settings code moves out of `strip_layers.rs`, `strip_lists.rs`, `strip_sizes.rs` and `thread/corner_menu.rs` into a new folder `ui/src/native/settings_pages/` with `page_rows.rs`, `page_sizes.rs`, `page_layers.rs`, `page_stack.rs` and `state_icons.rs` | three of those files are at or near 349 lines, and pieces 2 and 3 add pages | REVERSIBLE
- Tests named by finished contracts keep their names and stay in the files those contracts cite; where their subject moved they check the new rows | locked contracts point to them | REVERSIBLE
- The "Exit" icon is a small picture file in a new folder `ui/assets/state-icons/`, drawn by the code that already draws the model icons | no new drawing code and no new package | REVERSIBLE
- Red is used only for "Exit" | approved decision 7; the gray rule of the finished `model-strip` contract still holds for every other part of this page | REVERSIBLE
- With the "Close" row gone, Esc with the page shut still ends the chat as today | the row only did what Esc does | REVERSIBLE
- The new probe tests go in a new file `ui/src/pill_probes/page_scenes.rs` | `render_check.rs` is at 309 lines and three more pieces add scenes | REVERSIBLE
- `docs/vocab/USER_VOCABULARY.md` is updated to name the new rows, and the banned-words test is run after | its lines 164 to 168 still describe three dots and an X | REVERSIBLE
- Proof is `cargo test --locked -p leko-pill --lib` and `cargo test --locked -p leko-voice --test app_exit --test model_bar_guard`, both into `target/ladder`, with a limit of 1800 seconds | fast tests with no screen; the on-screen suites run once at the end with the user's yes | REVERSIBLE
