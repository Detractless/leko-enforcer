# Contract: model-remove

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. This contract is piece 3 of 4 in the queue `model-list-look`; the queue is opened with `/contract queue open model-list-look`.

## Goal
The voice service takes one new word, `remove_model_` and the model's id, and takes that model off the list. A downloaded model's folder goes to the Trash, nothing is deleted for good, and "Add model" offers the model again.

## Domains
Domains: data
Verify-Timeout: 1800

## Acceptance criteria

### What a remove does
- AC-001: Removing Claude, Gemini or Codex saves its id in a new list `removedModels` in `pill-config.json`, drops its row from `modelList`, drops its id from `hiddenModels`, lists it in `addModels` with its id and name, and runs no command; the same word a second time changes nothing.
  - evidence: voice_rs/tests/model_remove/main.rs "removing_a_tool_takes_its_row_off_the_list_and_offers_it_under_add_model"
  - breaker: The row comes back at the next check because the list is rebuilt from the four built-in models, or the tool is signed out or uninstalled.
- AC-002: Removing Instant changes the lists the same way and touches none of its files; when a turn needs a local model, Instant still answers if its files are ready, and the turn gets the one plain reply if they are not.
  - evidence: voice_rs/tests/model_remove/main.rs "instant_can_leave_the_list_and_still_answers_when_a_turn_needs_it"
  - breaker: With Instant off the list the app tries to load missing files, or a turn that needs a local model fails with an error instead of the plain line.
- AC-003: Removing a downloaded model moves its whole folder to the Trash through the one Trash step, its row leaves `modelList`, and it is offered in `addModels` again, also when it was downloaded in this same run; no other folder is touched.
  - evidence: voice_rs/tests/model_remove/main.rs "removing_a_downloaded_model_moves_only_its_folder_to_the_trash_and_offers_it_again"
  - breaker: The folder is deleted for good, or the model cannot be added again until the app restarts.
- AC-004: Only a folder with the catalog's own name for that model, directly inside the models folder, is ever moved; an unknown id, an empty id, or an id with a slash or two dots changes nothing and moves nothing.
  - evidence: voice_rs/tests/model_remove/main.rs "an_unknown_or_odd_id_changes_nothing_and_moves_no_folder"
  - breaker: An id made of dots and slashes sends the whole models folder, or a folder outside it, to the Trash.
- AC-005: A running or waiting download of that model is stopped first, as the stop word does, and a worker that has the model loaded is stopped before the folder moves.
  - evidence: voice_rs/tests/model_remove/main.rs "a_running_download_and_a_loaded_worker_are_stopped_before_the_folder_moves"
  - breaker: The download goes on writing into a folder that is already in the Trash, or the worker keeps answering from it.
- AC-006: A remove that would leave no model that is both ready and shown is refused with one plain line on stderr and changes nothing; added models count as models here and in the rule for hiding.
  - evidence: voice_rs/tests/model_remove/main.rs "the_last_ready_model_cannot_be_removed_and_added_models_count"
  - breaker: The user removes the last working model and the bar has nothing to answer with, or a remove is refused although a downloaded model is ready.
- AC-007: Removing the model that is in use moves the pick to the first model that is ready and shown; a pick that sits on an added model stays where it is when another model is removed, hidden or shown.
  - evidence: voice_rs/tests/model_remove/main.rs "removing_the_picked_model_moves_the_pick_and_a_picked_added_model_keeps_its_place"
  - breaker: Hiding Gemini quietly moves the pick off the user's downloaded model, because an added id is read as Instant.
- AC-008: The word `get_model_` and the id of a removed built-in model takes the id off `removedModels` and puts the row back in its fixed place, with no download started.
  - evidence: voice_rs/tests/model_remove/main.rs "add_model_brings_a_removed_built_in_back_in_its_place_with_no_download"
  - breaker: A removed tool can never be brought back, or bringing it back tries to download a model named "claude".

### The settings file
- AC-009: The removed list is saved through the one writer that saves by rename, and every other key in the file is kept as it was.
  - evidence: voice_rs/tests/model_remove/main.rs "the_removed_list_is_saved_by_rename_and_keeps_every_other_key"
  - breaker: A stop half-way through saving leaves a cut-off settings file, or the save drops the mute choice.
- AC-010: With an empty or broken settings file a remove prints one plain line, overwrites nothing and moves no folder; a missing file is handled by the same check that hiding and showing use.
  - evidence: voice_rs/tests/model_remove/main.rs "a_broken_settings_file_stops_a_remove_before_anything_moves"
  - breaker: The folder goes to the Trash first and the list cannot be saved after, so the model is gone but still listed.
- AC-011: A settings file written by an earlier version, with no `removedModels` key, shows every model as before, and the key is added only by the first remove.
  - evidence: voice_rs/tests/model_remove/main.rs "an_older_settings_file_without_the_removed_list_shows_every_model"
  - breaker: A missing key is read as "everything removed", or the app rewrites the file at start just to add an empty list.
- AC-012: When the Trash step fails, the model stays on the list with its folder in place, and one plain line on stderr says so.
  - evidence: voice_rs/tests/model_remove/main.rs "a_failed_trash_step_leaves_the_model_and_its_folder_in_place"
  - breaker: The row is taken off the list although the folder is still there, so the model shows up again as a surprise.

### Record and guardrails
- AC-013: The real Trash step is one small function that uses the macOS call Finder uses, so "Put Back" works, and it is passed in as a value; every test passes a stand-in that moves into a temporary folder, and no test names the real Trash or the real models folder.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "no_remove_test_touches_the_real_trash_or_the_real_models_folder"
  - breaker: A test run puts a folder in the user's real Trash or moves a real model.
- AC-014: Every test name that the finished contracts cite as evidence still exists in the file they cite.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "every_test_named_by_the_finished_bar_contracts_still_exists"
  - breaker: Fixing the pick rule renames a test of the finished `models-page` or `local-model-pick` contract.
- AC-015: Every code file this piece adds or changes has at most 349 lines, no folder it touches holds more than 8 code files, no em dash or en dash appears in them, no file is deleted, `Cargo.lock` gains no package, and nothing under the protected paths is changed.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "the_model_remove_keeps_every_size_folder_dash_and_protected_path_rule"
  - breaker: `voice_rs/src/main.rs` (348 lines) grows past the limit, a ninth code file lands in `voice_rs/src/model_choice/`, or the Trash call pulls a new package into `Cargo.lock`.

## Checklist coverage
- DATA-1 -> criterion:AC-009
- DATA-2 -> criterion:AC-010
- DATA-3 -> criterion:AC-011

## Derived checklist
Not used: this contract has Domain data.

## Edge cases
- The word arrives with an empty id -> AC-004
- The same word arrives twice -> AC-001
- The Trash step fails half-way -> AC-012
- Only one model is ready -> AC-006
- A folder with the same name is already in the Trash -> out-of-scope: the macOS call picks a free name itself; this is looked at in the one hand check at the end
- Instant's files are missing, Instant is off the list, and a turn needs a local model -> AC-002
- A turn is running on the model when it is removed -> out-of-scope: it ends the way a stopped worker ends today
- An older app version reads a file that has the new key -> out-of-scope: older versions keep keys they do not know and show every built-in model

## Out of scope
- Anything in the bar. Piece 4 adds the way to send the word.
- Uninstalling a tool or signing it out.
- Deleting for good, or emptying the Trash.
- Clearing a half-downloaded file left by a stopped download.
- The helper step that asks Claude when Instant is unsure. It has its own setting, and taking Claude off the list does not change it.
- Models from a Hugging Face name, from a file on this Mac or with an API key.
- Running the real Trash call in a test. It is checked once by hand at the end of the queue, with one empty folder made for it, only with the user's yes.
- Joining the work into the main version and installing it over the live app. Each needs its own yes.

## Decisions
- A removed download goes to the Trash | approved choice 6; this replaces "not in this build" of the earlier approved decision 5 and keeps its rule that the app never removes anything of the user's for good | REVERSIBLE
- Instant can leave the list and stays the fall-back with its files in place | approved choice 7; a turn that needs a local model must still get an answer | REVERSIBLE
- A removed built-in model is remembered in a new key, `removedModels`; a removed download needs no key | a download's row follows its folder, while a built-in row is rebuilt at every check | REVERSIBLE
- "Add model" brings a built-in back with the word it already sends, `get_model_` and the id | one way to add, and no new word for the bar | REVERSIBLE
- The rule for the last model is the same for removing and for hiding, and added models count in both | read in `voice_rs/src/model_choice/model_actions.rs` lines 52 to 59: today only the four built-in models count and an added pick is read as Instant; the first step of this piece is a failing test that shows it | REVERSIBLE
- The Trash call lives in `platform/macos/` and uses the Foundation package that `Cargo.lock` already holds | no new package; `ui/Cargo.toml` is not touched | REVERSIBLE
- If the Trash call cannot be built without a new package, the queue pauses and asks | `Cargo.lock` gains no package without the user's decision | REVERSIBLE
- The new code goes in a new folder `voice_rs/src/model_choice/removal/` with `mod.rs`, `removed_list.rs` and `folder_move.rs` | `model_choice/` already holds 8 code files | REVERSIBLE
- The new word is taken by the check that already takes the hide and show words | `voice_rs/src/main.rs` is at 348 of 349 lines and cannot take a new branch | REVERSIBLE
- The lists are changed only after the Trash step worked, and the Trash step runs only after the settings file was read | a failure at either step must leave the list and the folder agreeing | REVERSIBLE
- `docs/vocab/USER_VOCABULARY.md` and `docs/vocab/leko-ladder.json` gain the new word and the new key, and the banned-words test is run after | every action and key is named there | REVERSIBLE
- Proof is `cargo test --locked -p leko-voice --test model_remove --test model_list --test local_model_pick --test model_bar_guard` and `cargo test --locked -p leko-core --test banned_words`, both into `target/ladder`, with a limit of 1800 seconds | fast tests with no screen and no real Trash | REVERSIBLE
- Addition after the re-probe that followed piece 2: the Trash call reaches the same macOS call through the system-call bridge `platform/macos/src/objc.rs` already has, and `platform/macos/Cargo.toml` names no package for it | measured: naming the Foundation package there adds lines to `Cargo.lock`, and two finished test files hold `Cargo.lock` byte for byte (`voice_rs/tests/flywheel/layout_tests.rs:46`, `voice_rs/tests/live_teacher/source_scan.rs:68`); the approved point "no new package, built with what is there" is kept, and `Cargo.lock` does not change at all | REVERSIBLE
