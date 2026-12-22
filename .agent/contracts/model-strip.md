# Contract: model-strip

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. This contract is piece 2 of 3 in the queue `model-bar`; the queue is opened with `/contract queue open model-bar`.

## Goal
The message bar of the chat column gets a thin top strip: the name of the model in use on the left, three dots and an X on the right. A tap on the name grows the bar upward like a sandwich (strip, divider, the other models, divider, typing line), the three dots open the menu the same way, and the small capsule that floated at the top of the column is gone.

## Domains
Domains: ui, data
Verify-Timeout: 1800

## Acceptance criteria

### The closed bar
- AC-001: With no list open the message bar is one solid rounded box, 68 pt tall, between x = 12 and x = 328 of the column, with 20 pt corners: a 28 pt strip on top whose last point is a 1 pt divider, and under it the 40 pt typing line with the microphone and send buttons as today; the bar's bottom edge is the column's bottom edge.
  - evidence: ui/src/native/model_strip/strip_sizes.rs "the_closed_bar_is_a_28_point_strip_over_the_40_point_typing_line"
  - breaker: The strip is drawn as a second floating piece above the bar, the bar keeps its 40 pt height and the strip covers the typing line, or the divider is missing.
- AC-002: The strip holds, from the left, the model button (icon, name and a small down arrow in a 22 pt tall round-ended button that starts 5 pt inside the bar) and, at the right, the three dots (2 x 10 pt) and the X (9 x 9 pt), each in its own 22 x 24 pt click area, the X area ending 4 pt inside the bar's right edge; the areas never overlap, and each of the four names (Instant, Claude, Gemini, Codex) fits with none of it cut off.
  - evidence: ui/src/native/model_strip/strip_sizes.rs "the_model_button_the_dots_and_the_x_fit_the_strip_at_their_real_sizes"
  - breaker: The dots and the X are drawn larger than the app's real icons, a click on the dots lands on the X, or a name runs under the dots.
- AC-003: The dots and the X are drawn at 80 percent opacity and at full opacity while the pointer is over their own click area; the model button is never drawn lit, also while its list is open, and only its arrow flips to point up.
  - evidence: ui/src/native/model_strip/strip_layers.rs "the_dots_and_the_x_rest_at_eighty_percent_and_the_model_button_is_never_lit"
  - breaker: The model button looks hovered while its list is open, or the dots stay dim under the pointer.
- AC-004: Typed lines still grow the bar: each typed line past the first adds one line height to the typing line up to 5 lines and then the text scrolls inside, while the strip stays 28 pt and stays on top.
  - evidence: ui/src/native/model_strip/strip_sizes.rs "typed_lines_still_grow_the_typing_line_up_to_five_under_the_strip"
  - breaker: The second typed line is hidden because the bar no longer grows, or the strip grows with the text.

### The lists inside the bar
- AC-005: A tap on the model button opens the model list inside the bar: the bar grows upward by exactly 30 pt for each row plus 9 pt (4 pt above the rows, 4 pt below them and a 1 pt divider over the typing line), in the order strip, divider, rows, divider, typing line; the typing line and the column's bottom edge do not move by a single point.
  - evidence: ui/src/native/model_strip/strip_sizes.rs "an_open_list_adds_thirty_points_a_row_plus_nine_and_the_typing_line_stays_put"
  - breaker: The list opens above the strip or as a floating panel, the strip moves into the middle, or the typing line jumps when the list opens.
- AC-006: The model list holds only the other models, never the one in use, in the fixed order Instant, Claude, Gemini, Codex, so it has exactly 3 rows and no name shows twice in the bar; each row shows an icon, the name and a short hint at its right: "on this Mac" for Instant, "sends your message to Claude" (or Gemini, or Codex) for a tool that is set up, and "not set up" for one that is not.
  - evidence: ui/src/native/model_strip/strip_lists.rs "the_model_list_holds_only_the_other_models_in_a_fixed_order_with_their_hints"
  - breaker: The model in use is listed again under its own button, the order changes with the choice, or a hint is cut off at the row's edge.
- AC-007: A tap on a row that can be picked puts that model in the strip at once, folds the list so the bar is 68 pt again, and sends exactly one line to the voice service: `model_instant`, `model_claude`, `model_gemini` or `model_codex`.
  - evidence: ui/src/native/model_strip/strip_lists.rs "a_tap_on_a_model_row_swaps_it_into_the_strip_folds_the_list_and_sends_one_word"
  - breaker: The strip keeps the old name until the next restart, the list stays open, or the word is sent twice or not at all.
- AC-008: A row whose tool is not set up is drawn at 45 percent opacity, and a tap on it does nothing: no line is sent, the model in use stays, and the list stays open.
  - evidence: ui/src/native/model_strip/strip_lists.rs "a_row_that_is_not_set_up_is_dimmed_and_a_tap_on_it_does_nothing"
  - breaker: A tool that is missing on this Mac can be picked and every later message fails.
- AC-009: A tap on the three dots opens the menu inside the bar the same way, with its one row "Mute voice" showing its on or off state; a tap on that row flips the mute choice as today (`mute_on` or `mute_off`) and leaves the menu open.
  - evidence: ui/src/native/model_strip/strip_lists.rs "the_three_dots_open_the_mute_row_inside_the_bar"
  - breaker: The menu still drops down as a floating panel over the thread, or the mute row is lost.
- AC-010: Only one list is open at a time: opening one folds the other; a second tap on the same button, a tap on the thread above the bar, a tap on the empty part of the strip, or Esc folds the open list; Esc with no list open closes the column as today.
  - evidence: ui/src/native/model_strip/strip_lists.rs "only_one_list_is_open_at_a_time_and_esc_or_an_outside_tap_folds_it"
  - breaker: Both lists show at once and the bar is two lists tall, or Esc closes the whole column while a list is open.
- AC-011: A tap on the X closes the column exactly as the capsule's close button did, with a list open or not, and the next column opens with every list folded.
  - evidence: ui/src/native/model_strip/strip_lists.rs "the_x_closes_the_column_and_the_next_column_opens_with_the_lists_folded"
  - breaker: The X only folds the list, or the column reopens with a stale list open.

### The column around the bar
- AC-012: Nothing is drawn or clickable at the top right of the column where the capsule was, and the 32 pt band that was kept free for it is now 6 pt, so the thread, the thumbs and the rule cards start 26 pt higher and still lie between x = 12 and x = 328.
  - evidence: ui/src/native/thread/corner_menu.rs "the_column_has_no_capsule_and_keeps_a_six_point_top_margin"
  - breaker: An empty capsule-sized hole still takes clicks, or the thumbs and cards are placed 26 pt away from their click areas.
- AC-013: With any list open, and with 5 typed lines too, the column is never taller than 640 pt nor than the room it has on a small screen: the thread gives up height first and scrolls inside, and the bar with its open list is drawn whole.
  - evidence: ui/src/native/model_strip/strip_sizes.rs "the_column_stays_inside_its_room_with_a_list_open_and_the_thread_gives_up_height_first"
  - breaker: Opening the list pushes the top of the column under the menu bar, or the list is cut off at the top.
- AC-014: The bar, the strip and every row are drawn on a fully solid backing (alpha 1.0), the dividers use the bar's border gray, and every color is a neutral gray taken from `palette.rs`, in dark and in light.
  - evidence: ui/src/native/model_strip/strip_layers.rs "the_strip_and_rows_draw_solid_gray_parts_in_dark_and_light"
  - breaker: The rows are see-through over a bright window, the light theme gets dark rows, or a tinted color slips in.

### Settings the bar reads
- AC-015: The bar reads `chosenModel` (`instant`, `claude`, `gemini` or `codex`) and `modelTools` (a list of the tools that are set up) from `pill-config.json`; a config with no such keys, a missing, empty or corrupt config, or a value that is not one of the four means Instant with every outside tool shown as "not set up"; a chosen tool that is not in `modelTools` shows as Instant; reading never overwrites the file.
  - evidence: ui/src/timer_poll.rs "a_config_without_a_chosen_model_or_with_a_broken_one_means_instant"
  - breaker: An old config makes the pill fail to start, or a hand-typed value such as `gpt` shows an empty strip.
- AC-016: A change of `chosenModel` or `modelTools` in the file while the app runs is picked up without a restart: the strip shows the new model and a row changes between its hint and "not set up".
  - evidence: ui/src/daily_driver/settings_refresh.rs "a_chosen_model_change_is_picked_up_without_a_restart"
  - breaker: The strip shows the old model until the pill is quit and started again.

### Proof and guardrails
- AC-017: `leko-pill --render-probe` takes two more scene keys, `model` (one of the four) and `list` (`models`, `menu` or none), so the four states of the design (closed on Instant, open on Instant, closed on Claude, open on Claude) can each be written as a picture drawn by the app's own code.
  - evidence: ui/src/pill_probes/render_check.rs "scene_keys_model_and_list_draw_the_four_states_of_the_bar"
  - breaker: The review pictures can only show the closed bar, so the open list is never seen before it ships.
- AC-018: Every code file this piece adds or changes has at most 349 lines, no folder it touches holds more than 8 code files, no em dash or en dash appears in them, no file is deleted, `Cargo.lock` gains no package, `ui/Cargo.toml` and `ui/src/native/card_flow.rs` are the same as in the main version, and nothing under the protected paths is changed.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "the_model_strip_keeps_every_size_folder_dash_and_protected_path_rule"
  - breaker: `footer/layout.rs` or `footer/mode.rs` grows past the limit, a ninth file lands in a full folder, or `card_flow.rs` is edited.

## Checklist coverage
- UI-1 (empty: no outside tool is set up, so the list is Instant's 3 dimmed rows; loading: while Maeve is thinking the strip and both lists work and a pick applies from the next message; error: an unreadable config means Instant) -> criterion:AC-015
- UI-2 (Esc folds an open list and then closes the column; typing and Return work as today; opening a list and picking a row need a pointer, as the capsule menu did, and the choice can also be typed with the settings command that `model-choice` adds) -> criterion:AC-010
- UI-3 (smallest: the closed 68 pt bar and a short column on a small screen; largest: 5 typed lines with a list open inside the 640 pt column; names and hints are never cut off) -> criterion:AC-013
- DATA-1 -> out-of-scope: this piece only reads `pill-config.json`; saving the choice is in `model-choice`
- DATA-2 -> criterion:AC-015
- DATA-3 -> criterion:AC-015

## Derived checklist
Not used: this contract has Domains ui and data.

## Edge cases
- The config has no `chosenModel` and no `modelTools` (every install before this build) -> AC-015
- `chosenModel` is typed by hand as `gpt`, or `modelTools` is a text and not a list -> AC-015
- The chosen tool is removed from the Mac while the app runs -> AC-016
- The model list is open and the three dots are tapped -> AC-010
- A list is open and the user starts typing a second and third line -> AC-013
- A list is open when a reply arrives or a new turn starts (the list stays as it is; only a tap, Esc or closing the column folds it) -> AC-010
- Chips are showing above the bar when a list opens (they ride up on the bar's top edge and are not covered) -> AC-005
- A row is tapped twice quickly -> AC-007
- The column is closed with a list open and opened again -> AC-011
- The room for the column is smaller than the open bar itself -> out-of-scope: the tallest bar is about 235 pt (an estimate: 68 + 99 for the list + 4 more typed lines) and the smallest room on a 600 pt screen is larger than that; this is not measured on a real small screen
- VoiceOver or another screen reader reads the strip -> out-of-scope: the column has no screen reader support today and this piece does not add it

## Out of scope
- Who answers a message, saving the choice, and finding out which tools are set up. This piece draws the bar and sends the pick; `model-choice` does the rest.
- Brand logos for Claude, Gemini and Codex. All three use the same plain four-point spark.
- Picking a row with the keyboard, and a search box in the list.
- More menu rows than "Mute voice".
- Any change to the pill, the bubbles, the tables, the thumbs data or the rule cards other than their 26 pt move up.
- Running the on-screen suites under `tests/ui/native/`. The 5 suite files that name the capsule are reworked in this piece and run once at the end of the queue, only with the user's yes.
- Installing the build over the live app.

## Decisions
- Design version B is built: strip on top, a divider under it, only the other models in the list, a divider, the typing line | the user picked B from the side by side mock-up (`divider-compare.html`) | REVERSIBLE
- The capsule is removed, not kept beside the strip | the user said there were too many floating things; its three jobs (model, menu, close) move into the strip | REVERSIBLE
- The three-dots menu opens inside the bar like the model list, one list at a time | approved decision 2: nothing floats and there is no pop-up on a pop-up | REVERSIBLE
- Four models are listed (Instant, Claude, Gemini, Codex), so the list always has 3 rows | approved decision 3; a fixed row count keeps the open bar one known height | REVERSIBLE
- The hint for an outside tool is "sends your message to Claude" | approved decision 5: the row says plainly that the message leaves the Mac | REVERSIBLE
- The names Instant, Claude, Gemini and Codex and the keys `chosenModel` and `modelTools` are added to `docs/vocab/USER_VOCABULARY.md` and `docs/vocab/leko-ladder.json` before first use, and `core/tests/banned_words.rs` is run after | every name the user sees follows the one vocabulary; a search found none of these words banned | REVERSIBLE
- The pick travels as a plain action word (`model_claude`), the way `mute_on` does today (`ui/src/native/controller/thread_actions.rs:115`) | no new channel between the pill and the voice service | REVERSIBLE
- The strip shows a pick at once and then follows `pill-config.json` | the tap feels instant, and if the voice service refuses the pick the strip falls back on the next settings read | REVERSIBLE
- New code goes in a new folder `ui/src/native/model_strip/` with `strip_sizes.rs` (sizes and click areas, no drawing), `strip_lists.rs` (which list is open and its rows) and `strip_layers.rs` (drawing) | `native/` and `footer/` are full or one file from full, and sizes with no drawing test in milliseconds | REVERSIBLE
- `ui/src/native/thread/corner_capsule.rs` is renamed to `model_strip/strip_layers.rs` and rewritten there, and `corner_menu.rs` stays for the menu state and the top margin | no file is deleted, and the strip's drawing replaces the capsule's | REVERSIBLE
- The tests inside `footer/layout.rs` (343 lines) and `footer/mode.rs` (345 lines) move to test files before any line is added | both are within 6 lines of the 349 line limit | REVERSIBLE
- The list opens with the ease the bar already uses when typed lines grow, with no new timer and no tracking area | the resting pill stays as quiet as today | REVERSIBLE
- The guard test lives in a new test folder `voice_rs/tests/model_bar_guard/` | `voice_rs/tests/guardrails.rs` is at 286 lines and `voice_rs/tests/` already holds 8 loose files | REVERSIBLE
- This piece replaces the capsule and bar points of the dropped contract `thread-corner-column` (its AC-013, AC-016 and AC-017, and the capsule part of AC-002 and AC-008); every other point of it stays as built and its tests keep running | closed and dropped contracts are not edited | REVERSIBLE
- Proof is `cargo test --locked -p leko-pill --lib` and `cargo test --locked -p leko-voice --test model_bar_guard`, both into `target/ladder`, with a limit of 1800 seconds | fast tests with no screen; the on-screen suites run once at the end with the user's yes | REVERSIBLE
