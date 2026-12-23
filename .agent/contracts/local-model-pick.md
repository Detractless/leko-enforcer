# Contract: local-model-pick

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. This contract is piece 4 of 4 in the queue `models-settings`; the queue is opened with `/contract queue open models-settings`.

## Goal
A model added from the "Add model" page can be picked in the bar's model list like Instant, and the app then runs its turns on that model. If the picked model is gone, the app falls back to another ready model and says nothing is wrong.

## Domains
Domains: ui, data, cli
Verify-Timeout: 1800

## Acceptance criteria

### The bar's list
- AC-001: The bar's model list is built from `modelList`, not from a fixed set of four: every ready, shown model is offered by its name, on-device models first in the list's order, then the tools.
  - evidence: ui/src/native/model_strip/strip_shown_tests.rs "the_bar_list_is_built_from_the_model_list_and_offers_added_models_by_name"
  - breaker: A downloaded model has a switch on the Models page and never shows in the bar.
- AC-002: An added model shows the cube icon in gray unless its list entry names one of the icons the app ships; its name, when longer than the row, ends in three dots and never runs under the icon or the arrow.
  - evidence: ui/src/native/model_strip/strip_shown_tests.rs "an_added_model_shows_the_cube_icon_and_a_long_name_ends_in_dots"
  - breaker: An added model shows Instant's icon, or a long name is drawn over the arrow.
- AC-003: A tap on an added model's row sends `model_` followed by its id once, the strip shows its icon and name, and the pick applies from the next message, as for the four built-in models.
  - evidence: ui/src/native/model_strip/strip_shown_tests.rs "a_tap_on_an_added_model_sends_its_word_once_and_the_strip_shows_it"
  - breaker: The row is drawn and a tap picks nothing.
- AC-004: With more than 8 rows the bar's list stays 8 rows tall and scrolls inside the bar; with one shown model there is no list; a settings file with only the four built-in models gives the same rows in the same order as before this piece.
  - evidence: ui/src/native/model_strip/strip_shown_tests.rs "the_bar_list_scrolls_past_eight_rows_and_four_built_in_models_look_as_before"
  - breaker: Ten models push the bar off the screen, or the old order changes for a user who added nothing.

### Running on the picked model
- AC-005: The voice service accepts `model_` followed by an id only when that id is one of the four built-in names or a listed model that is ready; any other word changes nothing and prints one plain line on stderr.
  - evidence: voice_rs/tests/local_model_pick/main.rs "only_a_ready_listed_model_can_be_picked"
  - breaker: A model that is still downloading is picked and the next turn fails.
- AC-006: With an added model picked, the on-device worker is started with that model's folder as its model folder; picking another on-device model stops the running worker so that the next turn starts one on the new folder, and at no time are two on-device models loaded.
  - evidence: voice_rs/tests/local_model_pick/main.rs "the_worker_runs_on_the_picked_models_folder_and_only_one_is_ever_loaded"
  - breaker: The pick changes in the bar and every turn still runs on Instant, or two models stay in memory.
- AC-007: When a turn needs an on-device model (a tool is picked and fails, or a waiting question is answered), the app uses the picked model if it is on-device, else Instant if it is ready, else the first ready listed model, else the plain reply of piece 2.
  - evidence: voice_rs/tests/local_model_pick/main.rs "a_turn_that_needs_an_on_device_model_uses_the_first_one_that_is_ready"
  - breaker: A user with only an added model gets "That needs a model on this Mac" on every waiting question.
- AC-008: The line shown when a tool fails names the model that answered, for example "Gemini did not answer, so Qwen 4 answered.", and the decision log's `engine` field holds the id of the model that decided.
  - evidence: voice_rs/tests/local_model_pick/main.rs "the_fallback_line_and_the_decision_log_name_the_model_that_answered"
  - breaker: The log says `instant` for a decision another model made.
- AC-009: At start, a saved pick whose model is not ready (its folder is gone or fails the check) moves to the first shown ready model and is saved by rename keeping every other key, with one plain line on stderr; a saved pick that names an id the app does not know is handled the same way, and an unreadable settings file is left byte for byte.
  - evidence: voice_rs/tests/local_model_pick/main.rs "a_saved_pick_whose_model_is_gone_falls_back_and_is_saved_safely"
  - breaker: The app starts on a model that is not there and every turn shows the error state.
- AC-010: A settings file from before this piece (a pick of `instant`, `claude`, `gemini` or `codex`, no added models) loads with the same pick and the same behavior.
  - evidence: voice_rs/tests/local_model_pick/main.rs "an_older_settings_file_keeps_its_pick_and_behaves_as_before"
  - breaker: The update resets everyone to Instant.
- AC-011: The idle rule is unchanged for every on-device model: the worker is not started until a turn needs it and is unloaded after 300 seconds without one.
  - evidence: voice_rs/tests/local_model_pick/main.rs "an_added_model_is_loaded_only_for_a_turn_and_unloaded_when_idle"
  - breaker: Picking an added model keeps a gigabyte in memory all day.

### The settings command
- AC-012: The settings command accepts the id of a ready listed model for `chosenModel`; an id that is unknown or not ready is refused with a line on stderr that lists the names that can be used, a non-zero exit code and an unchanged file; setting the same id twice succeeds and changes nothing the second time.
  - evidence: cli/src/daily_driver/pill_config.rs "chosen_model_accepts_a_ready_listed_model_and_refuses_any_other_id"
  - breaker: The command saves an id the voice service then refuses, so the bar and the file disagree.

### The pages and guardrails
- AC-013: The picture probe's key `list` can draw the bar's list with an added model and with 9 rows, and in the dark and the light theme an added model's row is neutral gray.
  - evidence: ui/src/pill_probes/page_scenes.rs "the_bar_list_with_an_added_model_is_gray_in_dark_and_light"
  - breaker: The cube icon is drawn in a color.
- AC-014: Every test of this piece runs on tiny made-up model folders in a temporary folder with a stand-in worker; none loads a real model or names the user's real models folder.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "no_model_pick_test_loads_a_real_model_or_names_the_real_models_folder"
  - breaker: A test run loads a real model and uses a gigabyte of memory, or changes the installed models.
- AC-015: Every code file this piece adds or changes has at most 349 lines, no folder it touches holds more than 8 code files, no em dash or en dash appears in them, no file is deleted, `Cargo.lock` gains no package, nothing under the protected paths is changed, and every test name cited by a finished contract still exists.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "the_local_model_pick_keeps_every_size_folder_dash_and_protected_path_rule"
  - breaker: `strip_lists.rs` (329 lines) or `voice_rs/src/workers.rs` (329) grows past the limit.

## Checklist coverage
- UI-1 -> criterion:AC-004
- UI-2 -> out-of-scope: this piece adds rows to the bar's list and no new action; opening that list and picking a row need a pointer today, as the finished `model-strip` contract records, and the pick can be set without a mouse by the settings command in AC-012
- UI-3 -> criterion:AC-002
- DATA-1 -> criterion:AC-009
- DATA-2 -> criterion:AC-009
- DATA-3 -> criterion:AC-010
- CLI-1 -> criterion:AC-012
- CLI-2 -> criterion:AC-012
- CLI-3 -> criterion:AC-012

## Derived checklist
Not used: this contract has Domains ui, data, cli.

## Edge cases
- The picked model's folder is moved away while the app is off -> AC-009
- The picked model's folder is moved away while the app runs -> AC-007
- A model is picked while it is still downloading -> AC-005
- The settings file names a pick the app has never heard of -> AC-009
- Two on-device models are picked one after the other within a second -> AC-006
- Ten models are ready and shown -> AC-004
- Only an added model is on this Mac, and a tool is picked and fails -> AC-007
- The picked model is hidden on the Models page -> out-of-scope: piece 2 already moves the pick to the first shown ready model
- An added model gives worse answers than Instant -> out-of-scope: the list holds only models known to work; quality is checked before a model is listed, not by the app

## Out of scope
- A new kind of model, such as one that writes whole answers. Only models of the kind `route` are listed and picked.
- Any change to the engine or to the protected model files. An added model must already run on the engine as it is.
- Comparing models, a speed readout, and a memory readout.
- Picking a model by keyboard inside the bar's list.
- The listening and speaking models.
- Running the on-screen suites under `tests/ui/native/`; they run once at the end of the queue, only with the user's yes.
- Joining the work into the main version and installing it over the live app.

## Decisions
- The bar's fixed set of four becomes a list read from `modelList` | an added model cannot be shown by a fixed set; the four built-in names keep their ids and their words | REVERSIBLE
- The worker gets the model's folder through the folder option it already has | the engine and its protected files need no change | REVERSIBLE
- Only one on-device model is loaded at a time, and a new pick takes effect on the next turn | this Mac's memory and the 300 second idle rule | REVERSIBLE
- The order for "needs an on-device model" is: the picked one, then Instant, then the first ready listed model | the user's pick comes first and Instant is the model the app was tuned on | REVERSIBLE
- An added model shows the cube icon unless its list entry names a shipped icon | no icon files are fetched from the network | REVERSIBLE
- Past 8 rows the bar's list scrolls, with the same rule as the pages | one scroll rule in the bar | REVERSIBLE
- New voice tests go in `voice_rs/tests/local_model_pick/main.rs` and new bar tests in `ui/src/native/model_strip/strip_shown_tests.rs` | the files beside them are near the 349 line limit | REVERSIBLE
- Proof is `cargo test --locked -p leko-pill --lib`, `cargo test --locked -p leko-voice --test local_model_pick --test model_bar_guard` and `cargo test --locked -p leko-cli --lib pill_config`, all into `target/ladder`, with a limit of 1800 seconds | fast tests with no screen and no real model | REVERSIBLE
