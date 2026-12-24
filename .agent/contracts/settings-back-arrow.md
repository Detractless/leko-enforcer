# Contract: settings-back-arrow

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. This contract is piece 2 of 4 in the queue `model-list-look`; the queue is opened with `/contract queue open model-list-look`.

## Goal
The Settings page shows the same back arrow as the Models page, and on every page the arrow with its word is the one click that goes back. A click on an empty spot no longer shuts anything; holding the empty top row shuts Settings, the mirror of the hold that opens it.

## Domains
Domains: ui
Verify-Timeout: 1800

## Acceptance criteria

### The arrow
- AC-001: The Settings page shows the back arrow (the same shape, size, gray and place as on the Models page) and then the bold word "Settings", which starts where the word "Models" starts on the Models page; nothing is at the top right, no word is cut off, and the page is still 151 points tall.
  - evidence: ui/src/native/settings_pages/page_layers.rs "the_settings_title_has_the_back_arrow_and_starts_where_the_models_title_starts"
  - breaker: The arrow is drawn on top of the word, or the title jumps sideways when the page changes from Settings to Models.
- AC-002: On Settings, Models and Add model the back button is one area: the full height of the top row, from the left edge of the rows to 8 points past the end of the title word. A press there steps back one page: Add model to Models, Models to Settings, and Settings shuts the page.
  - evidence: ui/src/native/settings_pages/page_stack.rs "the_arrow_and_the_word_step_back_one_page_and_from_settings_shut_the_page"
  - breaker: Only the 6 point arrow takes the click, so the user has to aim, or the whole top row still goes back.

### Empty spots and the hold
- AC-003: A click on any other empty spot of a page (the rest of the top row, a line, the gaps between rows, the foot) changes nothing on Settings, Models and Add model: no page shuts, no page changes and no word is sent.
  - evidence: ui/src/native/settings_pages/page_stack.rs "a_click_on_an_empty_spot_changes_nothing_on_any_page"
  - breaker: A click on the top bar of Settings still goes back with no cue, which is the behaviour the user called weird.
- AC-004: A press on the empty part of the top row that is held as long as the hold that opens Settings (a 250 ms wait, then 550 ms, moving at most 4 points) shuts every open page; an earlier release changes nothing, and holding on after the shut does not open Settings again and does not start listening.
  - evidence: ui/src/native/settings_pages/page_stack.rs "a_hold_on_the_top_row_shuts_the_pages_once_and_a_longer_hold_does_not_open_them_again"
  - breaker: The hold shuts the page and 800 ms later opens it again, or a short click still shuts it.
- AC-005: Esc steps back one page like the arrow, a click on the thread or in another app shuts every page, and the next hold on the bar opens Settings again.
  - evidence: ui/src/native/settings_pages/page_stack.rs "back_steps_one_page_and_a_click_outside_shuts_every_page"
  - breaker: With empty clicks doing nothing, a click outside the bar also stops shutting the pages.
- AC-006: The keys work as before: Up and Down move the lit row and skip lines, Return or Space acts on the lit row, and the back arrow is never the lit row.
  - evidence: ui/src/native/settings_pages/page_stack.rs "arrow_keys_move_the_lit_row_return_acts_on_it_and_esc_shuts"
  - breaker: The new arrow joins the row list, so Up from "Mute voice" lands on a row that cannot be seen lit.

### Record and guardrails
- AC-007: In the dark and the light theme the arrow is neutral gray and "Exit" is still the only red on the Settings page.
  - evidence: ui/src/pill_probes/page_scenes.rs "the_settings_page_is_gray_except_the_red_exit_row_in_dark_and_light"
  - breaker: The arrow is drawn in the red of the "Exit" icon because both use the same icon code.
- AC-008: The scene key `menu` of the picture probe draws the Settings page with the arrow.
  - evidence: ui/src/pill_probes/page_scenes.rs "scene_key_menu_draws_the_settings_page_with_each_row_lit"
  - breaker: The probe still draws the title with no arrow, so pictures no longer show what is installed.
- AC-009: Every test name that the finished contracts cite as evidence still exists in the file they cite, with exactly two named swaps: the one already there, and `a_press_off_the_rows_shuts_the_page_and_holding_it_does_not_open_it_again`, which is gone and replaced by the hold test of AC-004.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "every_test_named_by_the_finished_bar_contracts_still_exists"
  - breaker: The old test is kept under a name that now says the opposite of what the bar does, or a third test is dropped without being named.
- AC-010: Every code file this piece adds or changes has at most 349 lines, no folder it touches holds more than 8 code files, no em dash or en dash appears in them, no file is deleted, `Cargo.lock` gains no package, and nothing under the protected paths is changed.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "the_settings_back_arrow_keeps_every_size_folder_dash_and_protected_path_rule"
  - breaker: `card_layers.rs` (347 lines), `thread/corner_menu.rs` (346 lines) or `app.rs` (345 lines) grows past the limit.

## Checklist coverage
- UI-1 -> out-of-scope: this piece adds no screen and loads nothing
- UI-2 -> criterion:AC-005
- UI-3 -> criterion:AC-001

## Derived checklist
Not used: this contract has Domain ui.

## Edge cases
- A click between the arrow and the word -> AC-002
- A click just right of the back area on the top row -> AC-003
- A press on the top row that slides more than 4 points before the hold is full -> AC-004
- A press kept down for 2 seconds after the pages shut -> AC-004
- A hold on the top row of the Models page -> AC-004
- Esc on the Add model page -> AC-005
- A right-click on the top row -> out-of-scope: piece 4 says what a right-click does on a page; here it does what it does today
- A longer title word in a later build -> out-of-scope: the back area is measured from the word, so it follows; no such word exists now

## Out of scope
- A lit look for the back button under the pointer.
- A new look while the hold counts down.
- Any change to Esc, to "Exit", or to what a click on the thread or in another app does.
- What a right-click does on a page (piece 4).
- Running the on-screen suites under `tests/ui/native/`. The files that shut a page by pressing its title are changed in this piece to click the arrow, and run once at the end of the queue, only with the user's yes.
- Joining the work into the main version and installing it over the live app. Each needs its own yes.

## Decisions
- Going back takes a click on the arrow or its word, or a hold on the top row; a plain click on an empty spot does nothing | the user's words of 2026-12-24: "either you hold or you have to click settings once it has that chevron pointing back, just like models"; this replaces the press rule of the finished `settings-rows` contract (its AC-005) and narrows "a press on the title" of the finished `models-page` contract (its AC-004) to the arrow and the word | REVERSIBLE
- The hold on the top row shuts every open page, on Models and Add model too | the hold that opens Settings opens the whole stack, so its mirror shuts the whole stack; the arrow is there for one step | REVERSIBLE
- The hold uses the same times as the opening hold (250 ms, then 550 ms, 4 points) | one hold to learn, and the tested timing code is reused | REVERSIBLE
- The back area is found by the page's own click code, with the width of the title word measured the way the model name is measured | a fixed number breaks when a title word changes | REVERSIBLE
- Tests named by finished contracts keep their names with new bodies, except the one named in AC-009 | its name would say the opposite of the new behaviour | REVERSIBLE
- The guard's one named swap becomes a list of two | the guard was written to allow exactly one; a list keeps it exact | REVERSIBLE
- The new guard test goes in `voice_rs/tests/model_bar_guard/list_look_rules.rs`, made in piece 1 | `main.rs` of that guard is at 262 lines | REVERSIBLE
- `docs/vocab/USER_VOCABULARY.md` is updated to say how a page is left | its lines still describe a press on the title | REVERSIBLE
- Proof is `cargo test --locked -p leko-pill --lib` and `cargo test --locked -p leko-voice --test model_bar_guard`, both into `target/ladder`, with a limit of 1800 seconds | fast tests with no screen; the on-screen suites run once at the end with the user's yes | REVERSIBLE
