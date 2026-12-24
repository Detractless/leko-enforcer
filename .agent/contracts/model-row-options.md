# Contract: model-row-options

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. This contract is piece 4 of 4 in the queue `model-list-look`; the queue is opened with `/contract queue open model-list-look`.

## Goal
A right-click on a model on the Models page removes nothing: the list moves away and the model gets its own page, with the back arrow and the model's name on top and two rows, "Get info" and "Remove". "Get info" opens three short lines about the model, and "Remove" takes the model off the list.

## Domains
Domains: ui
Verify-Timeout: 1800

## Acceptance criteria

### The model's own page
- AC-001: A right-click on any model row of the Models page removes nothing and sends no word; the Models list gives way to that model's own page, which shows the back arrow and the model's name as the bold title, then exactly these parts in order: the row "Get info" with its icon and a row arrow at its end, a 1 point line, the row "Remove" with its icon.
  - evidence: ui/src/native/settings_pages/one_model/option_rows.rs "a_right_click_on_a_model_opens_its_own_page_with_get_info_and_remove_and_sends_nothing"
  - breaker: The right-click removes the model at once, or the page opens for the row that is lit and not the row that was clicked.
- AC-002: One row list decides the rows, the page height and every click area of the model's page: it is 32 (top row) + 4 + 32 for each row + 9 for the line + 10 at the foot, which is 119 points; each row's click area is its own 32 point row, the line takes no click, and the bar changes height with the 200 ms motion it already uses.
  - evidence: ui/src/native/settings_pages/one_model/option_rows.rs "the_page_of_one_model_is_119_points_tall_and_each_row_takes_its_own_clicks"
  - breaker: The bar keeps the height of the longer Models list, so "Remove" floats over empty space, or a click on "Get info" lands on "Remove".
- AC-003: The back arrow with the model's name, and Esc, step back to the Models page at the scroll place it had; from the info page they step back to the model's page. Both new pages follow the rules of piece 2: the arrow and the title are the one back area, a click on an empty spot changes nothing, a hold on the top row shuts every page, and a click on the thread or in another app shuts every page.
  - evidence: ui/src/native/settings_pages/page_stack.rs "the_model_page_steps_back_to_models_and_the_info_page_steps_back_to_the_model"
  - breaker: Back from the model's page lands on Settings, or the Models list jumps to its top after every look at a model.
- AC-004: A right-click anywhere else does what it does today: on the bar it opens Settings, and on an open page off the model rows, the model's own page and the info page included, it does nothing.
  - evidence: ui/src/native/model_strip/strip_lists.rs "a_full_hold_or_a_right_click_opens_the_menu_and_an_early_release_opens_nothing"
  - breaker: Finding out where the right-click landed breaks the right-click that opens Settings.
- AC-005: The page belongs to a model by its id: when the settings file changes the page stays on the same model with its new state, and when that model leaves the list or the settings file cannot be read, the bar steps back to the Models page, which shows what it shows today.
  - evidence: ui/src/native/settings_pages/one_model/option_rows.rs "the_page_follows_its_model_by_id_and_steps_back_when_the_model_is_gone"
  - breaker: A download finishes while the page is open, the rows are renumbered, and "Remove" now belongs to a different model.

### Get info
- AC-006: A tap on "Get info" opens a page with the back arrow and the title "Info" and three quiet 12 point lines: the kind ("Local" or "Cloud via CLI"), the state ("Ready", "Not downloaded", "Downloading" or "Not set up"), and "Runs on this Mac" for a local model or "Your message is sent to" and the tool's name for a tool. The lines take no click and are never lit.
  - evidence: ui/src/native/settings_pages/one_model/info_lines.rs "get_info_shows_kind_state_and_where_the_message_goes_for_each_model_and_state"
  - breaker: Instant's lines claim that nothing leaves the Mac, or a tool that is not set up is shown as "Ready".
- AC-007: Nothing is cut off in the 348 point bar: every info line is shown in full for every built-in model and every state, and a model name too long for the title ends in dots and never runs under the edge.
  - evidence: ui/src/native/settings_pages/one_model/info_lines.rs "the_longest_info_line_fits_the_bar_and_a_long_name_ends_in_dots"
  - breaker: An added model with a long name pushes its title out of the bar.

### Remove
- AC-008: A click on "Remove" sends exactly one word, `remove_model_` and the id of the page's model, and steps back to the Models page; a second click sends nothing.
  - evidence: ui/src/native/settings_pages/one_model/option_rows.rs "remove_sends_one_word_for_the_pages_model_and_steps_back_to_models"
  - breaker: The word carries the id of the row that was lit on the Models page, or a double click sends it twice.
- AC-009: For the last model that is both ready and shown, "Remove" is dimmed, a click on it sends nothing and the page stays open; a model that is not ready or is hidden can always be removed.
  - evidence: ui/src/native/settings_pages/one_model/option_rows.rs "the_last_ready_model_shows_remove_dimmed_and_a_click_sends_nothing"
  - breaker: "Remove" looks live, the voice service refuses, and nothing tells the user why nothing happened.
- AC-010: On the Add model page a removed built-in model shows its name and its own icon with no size; a tap sends `get_model_` and its id once and steps back to Models, with no ring and no percent.
  - evidence: ui/src/native/settings_pages/add_model/add_rows.rs "a_removed_built_in_is_listed_with_no_size_and_a_tap_brings_it_back_with_no_ring"
  - breaker: A removed tool shows "0 MB" or a download ring, or it is not listed, so it can never be brought back.

### Keys, look and record
- AC-011: Everything works with the keys alone: Right arrow on a lit model row of the Models page opens that model's page; there Up and Down move between "Get info" and "Remove" and skip the line, Return or Space acts on the lit row, and Left arrow or Esc steps back one page, from the info page too.
  - evidence: ui/src/native/settings_pages/page_stack.rs "the_right_arrow_opens_the_model_page_and_the_keys_reach_get_info_and_remove"
  - breaker: The model's page can only be reached with a mouse that has a right button.
- AC-012: In the dark and the light theme everything on the model's page and the info page is neutral gray, except the word "Remove" with its icon, which is the red of "Exit" (0xFF6259 dark, 0xC4261D light).
  - evidence: ui/src/pill_probes/page_scenes.rs "the_model_page_is_gray_except_the_red_remove_row_in_dark_and_light"
  - breaker: The red leaks into "Get info" or the info lines, or a dimmed "Remove" is drawn gray so it reads as a different row.
- AC-013: The picture probe has the scene keys `one_model` and `one_model_info`, which draw the model's page and the info page.
  - evidence: ui/src/pill_probes/page_scenes.rs "scene_key_one_model_draws_the_model_page_and_the_info_page"
  - breaker: No picture can show the new pages, so a look change slips by unseen.
- AC-014: The parts of the two new pages are built when a page opens and dropped when it is left, so the Models page and the resting bar hold no more drawing layers than before this piece.
  - evidence: ui/src/native/settings_pages/one_model/option_layers.rs "the_parts_of_the_model_page_are_built_on_open_and_dropped_on_leave"
  - breaker: Every model keeps an unseen page in memory for the life of the bar.
- AC-015: The on-screen check for this piece is written: on the real bar it right-clicks a model, finds the model's name as the title with the two rows under it, steps back and finds the model still listed. It is run once at the end of the queue, only with the user's yes.
  - evidence: tests/ui/native/cards/pill-native-model-options.test.mjs "a right-click on a model opens its own page and removes nothing"
  - breaker: The fast tests pass but the real window never passes the right-click on, because it is taken as a press on the bar.
- AC-016: Every test name that the finished contracts cite as evidence still exists in the file they cite.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "every_test_named_by_the_finished_bar_contracts_still_exists"
  - breaker: Adding two pages to the page list renames a test of the finished `models-page` contract.
- AC-017: Every code file this piece adds or changes has at most 349 lines, no folder it touches holds more than 8 code files, no em dash or en dash appears in them, no file is deleted, `Cargo.lock` gains no package, and nothing under the protected paths is changed.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "the_model_row_options_keep_every_size_folder_dash_and_protected_path_rule"
  - breaker: `app.rs` (347 lines after piece 2) or `pill_probes/render_check.rs` (331 lines) grows past the limit, or `settings_pages/` gets a ninth code file.

## Checklist coverage
- UI-1 -> criterion:AC-005
- UI-2 -> criterion:AC-011
- UI-3 -> criterion:AC-007

## Derived checklist
Not used: this contract has Domain ui.

## Edge cases
- A right-click on a model while it downloads -> AC-006
- The list changes while the model's page is open -> AC-005
- The model is taken off the list by another way while its page is open -> AC-005
- The Models list was scrolled before the right-click -> AC-003
- A right-click on the row "No models", "Can't read settings" or "Add model" -> AC-004
- "Remove" is clicked twice quickly -> AC-008
- The only ready model -> AC-009
- A right-click on the list under the model name -> AC-004
- A model with a very long name -> AC-007
- A click with the Control key held -> out-of-scope: it arrives as a plain click today; the Right arrow key is the other way in

## Out of scope
- Choices that open inside the Models list or inside the row. The model gets a page of its own.
- The model's page from the list under the model name. In this build it opens from the Models page only.
- A third row. The mark at the end of a row on the Models page already sets up a tool and stops a download.
- A question before "Remove".
- More facts under "Get info", such as size on disk or the last use.
- A pop-up menu. Everything stays inside the bar.
- Any change to the show and hide switch, which stays on the Models page.
- Running the on-screen suites under `tests/ui/native/`. The file of AC-015 is written in this piece and run once at the end of the queue, only with the user's yes.
- Joining the work into the main version and installing it over the live app. Each needs its own yes.

## Decisions
- A right-click opens the model's own page and removes nothing | the user's words of 2026-12-24: a right-click does not remove right away, the current part moves out of the way so options can appear, and "I like option C", the picture where the list moves away and the model gets its own page | REVERSIBLE
- The page has two rows, "Get info" and "Remove", with a line between them | as drawn in the picture the user picked; a third row would repeat what the row's mark already does | REVERSIBLE
- "Get info" opens a page of its own with three lines | the row arrow in the picture is the bar's sign for "opens a page", as on the "Models" row of Settings, and nothing has to slide | REVERSIBLE
- The title of the model's page is the model's name with no icon, and the title of the info page is "Info" | as drawn in the picture; the user has just come from the model's page | REVERSIBLE
- "Remove" acts on one click, with no question, and steps back to Models | the right-click and then "Remove" are already two steps the user meant, a download can be put back from the Trash, and the list is where the result shows | REVERSIBLE
- "Remove" is red like "Exit" | it is the one row that takes something away; this widens the earlier approved rule that red is used only for "Exit", and the Models page itself stays all gray as the finished `models-page` contract says (its AC-009) | REVERSIBLE
- No info line says that nothing leaves the Mac | when Instant is unsure a helper step asks Claude by default (`docs/spec/teacher_policy.toml:23`) | REVERSIBLE
- The tool line keeps the plain sentence the old hint carried | piece 1 shortens the hint to "Cloud via CLI", and the user should still be able to read that the message is sent | REVERSIBLE
- The right-click reaches the page through the call that already handles it in `ui/src/native/app.rs`, with the place of the click added | today that call has no place and only opens Settings | REVERSIBLE
- The new code goes in a new folder `ui/src/native/settings_pages/one_model/` with `mod.rs`, `option_rows.rs`, `option_layers.rs` and `info_lines.rs`, and the two new icons are picture files in `ui/assets/state-icons/` | `settings_pages/` already holds 8 code files, and the icons are drawn by the code that draws the others | REVERSIBLE
- The on-screen helper `tests/ui/native/pill-probe.mjs` learns the heights of the two new pages | the on-screen files find rows by their place | REVERSIBLE
- `docs/vocab/USER_VOCABULARY.md` and `docs/vocab/leko-ladder.json` gain "Get info", "Remove", "Info" and the info lines, and the banned-words test is run after | every word the user reads is named there | REVERSIBLE
- Proof is `cargo test --locked -p leko-pill --lib`, `cargo test --locked -p leko-voice --test model_bar_guard` and `cargo test --locked -p leko-core --test banned_words`, all into `target/ladder`, with a limit of 1800 seconds | fast tests with no screen; the on-screen suites run once at the end with the user's yes | REVERSIBLE
