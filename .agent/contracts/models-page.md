# Contract: models-page

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. This contract is piece 2 of 4 in the queue `models-settings`; the queue is opened with `/contract queue open models-settings`.

## Goal
Settings gains a "Models" row that opens a Models page: one row per model with its icon, its name and one mark that shows its state (a download icon, a connect icon or a switch). The switch decides which ready models the bar offers, and with no model ready the bar leads to this page and nothing fails.

## Domains
Domains: ui, data
Verify-Timeout: 1800

## Acceptance criteria

### The pages
- AC-001: The Settings page shows the row "Models" with an arrow at its right end, between "Mute voice" and the line, and is 151 points tall; a tap on it, or Return on it, opens the Models page.
  - evidence: ui/src/native/settings_pages/page_rows.rs "the_settings_page_gains_a_models_row_with_an_arrow_and_is_151_points_tall"
  - breaker: The new row pushes "Exit" out of the page, or the row is drawn and takes no click.
- AC-002: The Models page shows a back arrow and the bold word "Models" at the top left, nothing at the top right, then the on-device models, a 1 point line, then the tools in the bar's own order (Claude, Gemini, Codex); its height comes from the same row list rule as Settings.
  - evidence: ui/src/native/settings_pages/model_rows.rs "the_models_page_lists_on_device_models_a_line_and_the_tools_in_the_bar_order"
  - breaker: The page has its own copy of the size rules, so a row is cut off when the list changes.
- AC-003: Each model row shows the model's 15 point icon, its name and exactly one mark at the right end: a download icon when its files are not on this Mac, a connect icon when its tool is not found or signed out, a switch when it is ready. No row shows a word for its state.
  - evidence: ui/src/native/settings_pages/model_rows.rs "each_model_row_shows_one_mark_for_its_state_and_no_state_word"
  - breaker: A row shows two marks, or a ready model shows the download icon.
- AC-004: The back arrow, a press on the title and Esc step back from Models to Settings; a click on the thread or in another app shuts both pages; the next hold opens Settings, not Models.
  - evidence: ui/src/native/settings_pages/page_stack.rs "back_steps_one_page_and_a_click_outside_shuts_every_page"
  - breaker: Esc on the Models page shuts everything or ends the chat, or the next hold opens on the Models page.
- AC-005: On the Models page Up and Down move the lit row and skip the lines, Return or Space does what a tap on that row does, and Esc steps back.
  - evidence: ui/src/native/settings_pages/page_stack.rs "keys_work_on_the_models_page_as_on_settings"
  - breaker: A switch or the connect mark can only be reached with the mouse.
- AC-006: With more than 8 rows the page stays 8 rows tall and its rows scroll inside the bar with the wheel and with Up and Down, the lit row always stays in view, and the title row does not move; with 9 made-up rows the ninth can be reached and tapped.
  - evidence: ui/src/native/settings_pages/page_sizes.rs "a_page_of_nine_rows_stays_eight_rows_tall_and_scrolls_inside_the_bar"
  - breaker: The bar grows past the screen, or the ninth row cannot be reached.
- AC-007: A name of 24 characters is drawn in full or ends in three dots and never runs under the mark; pages of 1 row and of 9 rows cut off no row and no text.
  - evidence: ui/src/native/settings_pages/model_rows.rs "a_long_name_ends_in_dots_and_never_runs_under_the_mark"
  - breaker: A long model name is drawn over the switch.
- AC-008: The page shows the last list it read at once and redraws when a newer one arrives; an empty list shows one dimmed row "No models"; a settings file that cannot be read shows one dimmed row "Can't read settings" and no switch.
  - evidence: ui/src/native/settings_pages/model_rows.rs "an_empty_list_and_an_unreadable_file_each_show_one_plain_row"
  - breaker: The page is blank or the bar crashes when the list is empty or the file is broken.
- AC-009: In the dark and the light theme the Claude and Gemini icons keep their own colors, and every other pixel of the Models page is neutral gray: the other icons, the three marks, the texts and the lit row.
  - evidence: ui/src/pill_probes/page_scenes.rs "the_models_page_is_gray_except_the_two_colored_model_icons_in_dark_and_light"
  - breaker: A state mark is drawn in color, or the red of "Exit" leaks onto this page.
- AC-010: The picture probe has a scene key `models` that draws the Models page in each state (first start with nothing ready, mixed, 9 rows).
  - evidence: ui/src/pill_probes/page_scenes.rs "scene_key_models_draws_the_models_page_in_each_state"
  - breaker: The new page has no picture, so a later change to its look goes unseen.

### The list of models and their states
- AC-011: The voice service works out the state of every model and writes them as the ordered key `modelList` in `pill-config.json` (each entry has `id`, `name`, `group` of `device` or `tool`, and `state` of `ready`, `missing` or `connect`) at start, when the page opens (the bar sends `check_models`) and after every change.
  - evidence: voice_rs/tests/model_list/main.rs "the_voice_service_writes_the_ordered_model_list_with_one_state_each"
  - breaker: The bar guesses the states itself, so a model with no files is shown as ready.
- AC-012: An on-device model is `ready` only when its folder passes the engine's own file check; a missing folder, an empty folder and a folder with a missing file are all `missing`; the check starts no worker and loads no model.
  - evidence: voice_rs/tests/model_list/main.rs "an_empty_or_half_filled_model_folder_is_missing_and_the_check_loads_nothing"
  - breaker: An empty folder counts as ready, or opening the page loads the model into memory.
- AC-013: A tool is `ready` when its command is found in the places the app already looks, and `connect` when it is not found.
  - evidence: voice_rs/tests/model_list/main.rs "a_tool_that_is_not_found_is_connect_and_a_found_one_is_ready"
  - breaker: Gemini is looked for as `gemini` and not as the `agy` command the app really starts.
- AC-014: Every write of `pill-config.json` in this piece goes to a side file that is then renamed into place, and keeps every key it does not own.
  - evidence: voice_rs/tests/model_list/main.rs "the_list_is_saved_by_rename_and_keeps_every_other_key"
  - breaker: A write that stops halfway leaves half a file, or `muteVoice` is lost.
- AC-015: A missing settings file is created; an empty or broken one is left byte for byte, with one plain line on stderr that names the file, and the app runs on the built-in list.
  - evidence: voice_rs/tests/model_list/main.rs "a_broken_settings_file_is_reported_in_one_line_and_never_overwritten"
  - breaker: A broken file is silently replaced and the user's saved choices are gone.
- AC-016: A settings file written before this piece, with no `modelList` and no `hiddenModels`, loads as it did: every model is shown, the picked model stays picked, and until the first list arrives the bar builds its rows from `modelTools`.
  - evidence: ui/src/native/model_strip/strip_shown_tests.rs "an_older_settings_file_shows_every_model_and_keeps_the_pick"
  - breaker: After the update the bar's list is empty until the user opens the Models page.

### The switch
- AC-017: A tap on a ready model's switch flips it and sends one word (`hide_model_` or `show_model_` followed by the model's id); the voice service saves the hidden ids in the key `hiddenModels`, and the bar's model list offers only models that are ready and not hidden.
  - evidence: ui/src/native/model_strip/strip_shown_tests.rs "the_bar_list_offers_only_ready_models_that_are_not_hidden"
  - breaker: A hidden model is still offered in the bar, or the switch moves and nothing is saved.
- AC-018: The switch of the last shown ready model cannot be turned off: a tap leaves it on and sends nothing. With one shown model the bar's strip shows no list arrow and a tap on it opens no list.
  - evidence: ui/src/native/model_strip/strip_shown_tests.rs "the_last_shown_model_cannot_be_hidden_and_a_lone_model_has_no_list"
  - breaker: Every model can be hidden and the bar is left with nothing to pick.
- AC-019: Hiding the picked model moves the pick to the first shown ready model and saves it; a word for an id that is not in the list changes nothing and prints one plain line on stderr.
  - evidence: voice_rs/tests/model_list/main.rs "hiding_the_picked_model_moves_the_pick_and_an_unknown_id_changes_nothing"
  - breaker: The bar keeps running on a model the user just hid, or a made-up id is saved.

### Connect
- AC-020: A tap on a connect mark sends `connect_model_` followed by the id; the voice service looks for the tool again; when it is found the row gets its switch, and when it is still missing the service opens that tool's set-up web page once, through the system's `open` command.
  - evidence: voice_rs/tests/model_list/main.rs "connect_looks_again_and_opens_the_set_up_page_only_when_the_tool_is_missing"
  - breaker: The set-up page opens for a tool that was just installed, or two taps open two pages at once.
- AC-021: The set-up pages are one fixed table of `https` addresses, one per tool, and only an address from that table is ever opened; an id with no entry opens nothing.
  - evidence: voice_rs/src/model_choice/model_setup.rs "only_fixed_https_set_up_pages_are_ever_opened"
  - breaker: Text from the settings file or from the bar reaches the `open` command.
- AC-022: A tool whose call ends with an error that says the user is signed out goes to `connect`, the bar's pick moves to the first shown ready model, and a tap on its connect mark opens the set-up page and marks it ready again; a call that times out or fails for another reason leaves it ready.
  - evidence: voice_rs/tests/model_list/main.rs "a_signed_out_tool_goes_back_to_connect_and_a_timeout_does_not"
  - breaker: One slow answer removes a working tool from the bar.

### No model ready
- AC-023: With no model ready the bar's strip shows the download icon in place of a model's icon and name, and a tap on it opens the Models page, whose back arrow leads to Settings.
  - evidence: ui/src/native/model_strip/strip_shown_tests.rs "with_no_model_ready_the_strip_shows_the_download_icon_and_opens_the_models_page"
  - breaker: The strip still says "Instant" when its files are not on this Mac.
- AC-024: With no model ready, Return on a typed message sends nothing, keeps the text in the typing line and opens the Models page; a spoken message makes the voice service send one `models_needed` event, on which the bar opens the Models page. Neither shows the error state.
  - evidence: voice_rs/tests/model_list/main.rs "a_message_with_no_model_ready_opens_the_models_page_and_is_not_an_error"
  - breaker: The first message after a fresh set-up fails with the error look, or the typed text is lost.
- AC-025: When a turn needs an on-device model and none is ready (the picked tool fails, or a waiting question is answered), the user gets one plain reply, "That needs a model on this Mac. Open Models to get one.", and no error state.
  - evidence: voice_rs/tests/model_list/main.rs "a_turn_that_needs_an_on_device_model_gets_one_plain_reply_when_none_is_ready"
  - breaker: A tool-only set-up crashes or hangs on the first waiting question.
- AC-026: In this piece a tap on a download mark sends nothing and changes nothing.
  - evidence: ui/src/native/settings_pages/model_rows.rs "a_tap_on_a_download_mark_does_nothing_in_this_piece"
  - breaker: The tap sends a word the voice service does not know yet and the turn loop logs an error.

### Guardrails
- AC-027: The parts of the Models page are built when it opens and dropped when it shuts or steps back to Settings.
  - evidence: ui/src/native/settings_pages/page_layers.rs "the_models_page_parts_are_built_on_open_and_dropped_on_leave"
  - breaker: Every model row stays in memory after the page shuts.
- AC-028: Every code file this piece adds or changes has at most 349 lines, no folder it touches holds more than 8 code files, no em dash or en dash appears in them, no file is deleted, `Cargo.lock` gains no package, nothing under the protected paths is changed, and every test name cited by a finished contract still exists.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "the_models_page_keeps_every_size_folder_dash_and_protected_path_rule"
  - breaker: `strip_lists.rs` (329 lines) or `voice_rs/src/main.rs` (348) grows past the limit.

## Checklist coverage
- UI-1 -> criterion:AC-008
- UI-2 -> criterion:AC-005
- UI-3 -> criterion:AC-007
- DATA-1 -> criterion:AC-014
- DATA-2 -> criterion:AC-015
- DATA-3 -> criterion:AC-016

## Derived checklist
Not used: this contract has Domains ui, data.

## Edge cases
- The `Instant` folder exists and is empty -> AC-012
- Every model is hidden but one, and that one is tapped -> AC-018
- The picked model is hidden -> AC-019
- "Connect" is tapped twice quickly -> AC-020
- A tool is removed from the Mac while the page shows -> AC-011
- A tool is found on disk and signed out -> AC-022
- The settings file is broken -> AC-015
- A message is typed or spoken before any model is ready -> AC-024
- Nine models are listed -> AC-006
- A reply arrives while the Models page shows -> out-of-scope: the installed look already keeps the page open and grows the card; that is unchanged here
- The Mac is offline when the set-up page opens -> out-of-scope: the browser shows its own offline page; the app makes no web request in this piece

## Out of scope
- Downloading a model, the progress ring and the "Add model" row and page (piece 3).
- Offering a downloaded model in the bar's list and running turns on it (piece 4).
- Removing a model from this Mac (approved decision 5).
- A sign-in check before a tool's first use (approved decision 4).
- The listening and speaking models. Only the models the bar offers are covered.
- Remembering a signed-out tool across a restart. After a restart it is ready until its next failed call.
- Running the on-screen suites under `tests/ui/native/`; new ones for back, switch and scroll are written here and run once at the end of the queue, only with the user's yes.
- Joining the work into the main version and installing it over the live app.

## Decisions
- The voice service works out the states and writes them to `pill-config.json`; the bar only reads them | the bar already reads that file and only the voice service can check model files and tools | REVERSIBLE
- Hidden models are saved as `hiddenModels`, not as a list of shown ones | a missing key then means everything is shown, so older files and newly added models need no change | REVERSIBLE
- The bar's own order is kept: Instant, a line, then Claude, Gemini, Codex | the mock-up showed Codex before Gemini; one order in the bar and on the page is easier to learn | REVERSIBLE
- The bar tells the voice service with plain words (`check_models`, `hide_model_claude`, `show_model_claude`, `connect_model_claude`) on the path the model words already use | no new channel, and `voice_rs/src/main.rs` is at 348 of 349 lines | REVERSIBLE
- "Signed out" is read from a failed call whose error text holds one of a short fixed list of phrases; a timeout never counts | approved decision 4, without removing a tool for one slow answer | REVERSIBLE
- The set-up page addresses are checked against each tool's own site when this piece is built | they are not in the code today | REVERSIBLE
- The reply when no on-device model is ready is "That needs a model on this Mac. Open Models to get one." | plain words, and it names the page that fixes it | REVERSIBLE
- A page scrolls past 8 rows | 8 rows keep the bar under 300 points; the rule reuses the list scroll the rule cards already have | REVERSIBLE
- New voice code goes in `voice_rs/src/model_choice/model_list.rs` and `model_setup.rs`, new bar tests in `ui/src/native/model_strip/strip_shown_tests.rs`, the page rows in `ui/src/native/settings_pages/model_rows.rs` | the files beside them are near the 349 line limit | REVERSIBLE
- The tests run the tool search and the `open` step against stand-in commands in a temporary folder | no test opens a browser or touches the live settings file | REVERSIBLE
- Proof is `cargo test --locked -p leko-pill --lib` and `cargo test --locked -p leko-voice --lib --test model_list --test model_bar_guard`, both into `target/ladder`, with a limit of 1800 seconds | fast tests with no screen | REVERSIBLE
