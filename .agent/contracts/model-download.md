# Contract: model-download

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. This contract is piece 3 of 4 in the queue `models-settings`; the queue is opened with `/contract queue open models-settings`.

## Goal
A tap on a download mark fetches that model from Hugging Face, shows a ring with the percent, and makes the model ready only after every file is checked. An "Add model" page lists the models known to work with the app, each with its size.

## Domains
Domains: ui, data, web, cli
Verify-Timeout: 1800

## Acceptance criteria

### The fixed list of models
- AC-001: The models that can be downloaded are one fixed list, `docs/spec/model_catalog.toml`, built into the app; each entry has an id, a name, a Hugging Face repository, a revision pinned as a 40 character commit id, a folder name, a kind, and for every file its name, its size in bytes and its SHA-256.
  - evidence: core/src/model_catalog/catalog_entry.rs "the_built_in_catalog_loads_and_every_entry_is_complete"
  - breaker: An entry points at a branch name, so the files behind it can change after the app shipped.
- AC-002: The list is refused, with one line that names the entry and the field, when two entries share an id, an id is `claude`, `gemini` or `codex`, a file or folder name holds a slash or two dots, a size or checksum is missing, the revision is not 40 hex characters, or the kind is not `route`.
  - evidence: core/src/model_catalog/catalog_entry.rs "a_bad_catalog_entry_is_refused_with_the_entry_and_field_named"
  - breaker: A file name such as `../../x` writes outside the models folder.
- AC-003: An empty list is valid: the app starts, and "Add model" shows one dimmed row, "No models to add".
  - evidence: core/src/model_catalog/catalog_entry.rs "an_empty_catalog_is_valid"
  - breaker: The app refuses to start when no address has been entered yet.

### The download worker
- AC-004: `leko-model-fetch` with no id, an unknown option, or an id that is not in the list prints its usage on stderr, ends with code 2 and writes nothing.
  - evidence: daemon/tests/model_fetch/main.rs "wrong_arguments_print_usage_and_exit_2_and_write_nothing"
  - breaker: A typo in the id creates an empty model folder that the app then picks up.
- AC-005: Progress goes to stdout as one JSON line per step (`id`, `percent`, `done` bytes, `total` bytes), errors go to stderr as one plain line, and the exit code says what happened: 0 ready, 2 usage, 3 no space, 4 network, 5 check failed, 6 stopped.
  - evidence: daemon/tests/model_fetch/main.rs "progress_is_json_on_stdout_errors_are_plain_on_stderr_and_each_end_has_its_code"
  - breaker: An error line lands in stdout and the voice service reads it as progress.
- AC-006: Running it for a model that is already ready ends with code 0, sends no request and changes no file; running it again after a stop goes on from the bytes already on disk.
  - evidence: daemon/tests/model_fetch/main.rs "a_second_run_downloads_nothing_and_a_run_after_a_stop_resumes"
  - breaker: Every tap downloads the whole model again, or a second run breaks a ready model.
- AC-007: Before the first request it checks free space: the bytes still to fetch plus 1000 MB must be free, or it ends with code 3, sends no request and writes nothing.
  - evidence: daemon/tests/model_fetch/download_steps.rs "too_little_free_space_ends_with_code_3_before_any_request"
  - breaker: The download fills the disk and stops halfway.
- AC-008: Files are written into a side folder (the model's folder name with `.partial` added); each file's size and SHA-256 are checked, then the engine's own folder check runs, and only then is the side folder renamed into place. The model's real folder never exists in a half-filled state.
  - evidence: daemon/tests/model_fetch/download_steps.rs "the_model_folder_appears_only_after_every_file_and_the_folder_check_pass"
  - breaker: The app starts a turn on a model with half its weights.
- AC-009: A file with the wrong size or checksum ends the run with code 5, the model's real folder is not created, and the next run fetches that file again from its start; a server that does not honor a request to resume makes the file start from zero.
  - evidence: daemon/tests/model_fetch/download_steps.rs "a_wrong_checksum_ends_with_code_5_and_the_file_is_fetched_again_next_time"
  - breaker: A damaged file is kept forever and every retry fails the same way.
- AC-010: An empty model folder already in place is filled by the rename; a folder that is in place, not empty and fails the engine's check is moved aside under a new name with the date and time, never removed; a folder that passes the check is never changed, also when it was put there by hand.
  - evidence: daemon/tests/model_fetch/download_steps.rs "an_empty_folder_is_filled_a_broken_one_is_moved_aside_and_a_good_one_is_left_alone"
  - breaker: A download wipes a model the user installed by hand.
- AC-011: The worker ends with code 6 when it gets a stop signal or its input closes (the voice service is gone), and keeps the side folder for the next run.
  - evidence: daemon/tests/model_fetch/download_steps.rs "a_stop_or_a_closed_input_ends_with_code_6_and_keeps_the_side_folder"
  - breaker: The worker goes on downloading for an hour after "Exit".

### The web side
- AC-012: Every request has a 15 second limit to connect and ends when no byte arrives for 30 seconds; both end the run with code 4, keep the side folder, and the row shows the hint "Offline".
  - evidence: daemon/tests/model_fetch/network_checks.rs "a_dead_or_stalled_server_ends_with_code_4_inside_the_time_limits"
  - breaker: A stalled connection leaves the ring at 40% for ever.
- AC-013: Requests go only to `https://huggingface.co`, and a redirect is followed only to an `https` address whose host is `huggingface.co` or ends in `.huggingface.co` or `.hf.co`; the one other base address accepted is a loopback address given as an option, which the tests use, and any other value is a usage error.
  - evidence: daemon/tests/model_fetch/network_checks.rs "only_hugging_face_hosts_and_a_loopback_test_address_are_ever_contacted"
  - breaker: A redirect sends the download to another site, or a plain `http` address is used.
- AC-014: Nothing the server sends is trusted: file names come only from the list, a file is cut off and fails as soon as more bytes arrive than the list says, and an error page or a sign-in page fails the size or checksum check.
  - evidence: daemon/tests/model_fetch/network_checks.rs "an_oversized_reply_or_an_error_page_fails_the_check"
  - breaker: A server that sends bytes without end fills the disk.
- AC-015: Every request carries the client name `leko-model-fetch` and no token, no cookie and nothing about the user or this Mac.
  - evidence: daemon/tests/model_fetch/network_checks.rs "requests_carry_a_plain_client_name_and_nothing_about_the_user"
  - breaker: The user's account name or a saved token is sent to an outside service.
- AC-016: A second request for a model that is already downloading starts no second worker, and a request for another model waits and starts when the first ends; only one download runs at a time.
  - evidence: voice_rs/tests/model_fetch_run/main.rs "a_second_tap_starts_no_second_download_and_another_model_waits_its_turn"
  - breaker: Two taps start two workers that write the same file.

### The voice service
- AC-017: On `get_model_` followed by a listed id the voice service starts the worker for that id, and on `stop_model_` followed by the id, and on `app_exit`, it stops the worker and every child of it; an id that is not in the list starts nothing and prints one plain line on stderr.
  - evidence: voice_rs/tests/model_fetch_run/main.rs "get_starts_the_worker_stop_and_exit_end_it_and_an_unknown_id_starts_nothing"
  - breaker: Text from the bar reaches the worker's command line unchecked.
- AC-018: While a worker runs the voice service sends the bar `model_progress` events (id and whole percent) at most 4 a second, and one last event when it ends that says how: `ready`, `stopped`, `no_space`, `offline`, `failed` or `unavailable`.
  - evidence: voice_rs/tests/model_fetch_run/main.rs "progress_is_relayed_at_most_four_times_a_second_with_one_last_event"
  - breaker: Hundreds of events a second wake the bar and drain the battery.
- AC-019: When a download ends as ready the voice service works out the model list again, so the row gets its switch, and when the worker program is not found beside the voice service a tap ends as `unavailable` and nothing else happens.
  - evidence: voice_rs/tests/model_fetch_run/main.rs "a_finished_download_makes_the_model_ready_and_a_missing_worker_is_unavailable"
  - breaker: The download finishes and the row still shows the download mark until the app restarts.
- AC-020: The settings file gains two things: the state `loading` in `modelList` and the key `addModels` (id, name, size text) for listed models that are not on this Mac; both are saved by rename keeping every other key, and a file without them loads as before.
  - evidence: voice_rs/tests/model_fetch_run/main.rs "add_models_and_loading_are_saved_by_rename_and_older_files_still_load"
  - breaker: An older settings file makes the Models page empty after the update.

### The bar
- AC-021: A tap on a download mark, or Return on that row, sends `get_model_` and the id once, and the mark becomes a ring that fills with the percent, with the percent as a number beside it.
  - evidence: ui/src/native/settings_pages/model_rows.rs "a_tap_on_the_download_mark_starts_one_download_and_shows_the_ring_and_percent"
  - breaker: The ring shows and no download was asked for, or two taps ask twice.
- AC-022: A tap on the ring, or Return on that row, sends `stop_model_` and the id once, and the row goes back to its download mark.
  - evidence: ui/src/native/settings_pages/model_rows.rs "a_tap_on_the_ring_stops_the_download"
  - breaker: A download once started cannot be stopped.
- AC-023: A download that fails puts the download mark back with one dimmed hint beside it, "No space", "Offline", "Failed" or "Unavailable", which stays until the next tap on that row or until the page shuts; with a hint and a 24 character name the name ends in dots and nothing overlaps.
  - evidence: ui/src/native/settings_pages/model_rows.rs "a_failed_download_shows_one_short_hint_and_the_download_mark"
  - breaker: A failed download looks the same as one that was never started.
- AC-024: Downloads go on when the pages shut; when the Models page opens again the row shows the ring at the latest percent.
  - evidence: ui/src/native/settings_pages/model_rows.rs "a_download_goes_on_after_the_page_shuts_and_the_ring_is_back_on_reopen"
  - breaker: Shutting settings stops a 1 GB download at 90%.
- AC-025: The Models page ends with a line and the row "Add model" with a plus icon, which opens the "Add model" page: a back arrow, the title, and one row for each listed model that is not on this Mac, with its icon, its name, its size and a download mark; with nothing to add it shows one dimmed row, "No models to add".
  - evidence: ui/src/native/settings_pages/add_model/add_rows.rs "the_add_model_page_lists_each_missing_model_with_its_size_or_one_plain_row"
  - breaker: A model already on this Mac is offered again, or an empty list shows a blank page.
- AC-026: A tap on a row of the "Add model" page starts its download and steps back to the Models page, where that model now has a row with the ring; Up, Down, Return, Space and Esc work on the page as on the others; sizes read as whole MB under 1 GB and as GB with one decimal from there.
  - evidence: ui/src/native/settings_pages/add_model/add_rows.rs "a_tap_on_add_starts_the_download_and_steps_back_to_models"
  - breaker: The download starts and the user is left on a page that shows nothing of it.
- AC-027: The ring, the percent, the plus icon, the sizes and the hints are neutral gray in the dark and the light theme, and the picture probe has a scene key `add` and a ring state for the key `models`.
  - evidence: ui/src/pill_probes/page_scenes.rs "the_ring_the_hints_and_the_add_model_page_are_gray_in_dark_and_light"
  - breaker: The ring is drawn in the system's blue.

### Guardrails
- AC-028: No test contacts an outside address or writes outside a temporary folder: every test serves a tiny made-up model from this Mac, and no test names the user's real models folder.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "no_download_test_reaches_the_internet_or_the_real_models_folder"
  - breaker: A test run downloads a real model onto a Mac with 2 GB free, or changes the installed models.
- AC-029: Every code file this piece adds or changes has at most 349 lines, no folder it touches holds more than 8 code files, no em dash or en dash appears in them, no file is deleted, `Cargo.lock` gains no package, nothing under the protected paths is changed, and every test name cited by a finished contract still exists.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "the_model_download_keeps_every_size_folder_dash_and_protected_path_rule"
  - breaker: A download library is added and the lock file gains packages.

## Checklist coverage
- UI-1 -> criterion:AC-025
- UI-2 -> criterion:AC-026
- UI-3 -> criterion:AC-023
- DATA-1 -> criterion:AC-008
- DATA-2 -> criterion:AC-009
- DATA-3 -> criterion:AC-010
- WEB-1 -> criterion:AC-012
- WEB-2 -> criterion:AC-014
- WEB-3 -> criterion:AC-016
- CLI-1 -> criterion:AC-004
- CLI-2 -> criterion:AC-005
- CLI-3 -> criterion:AC-006

## Derived checklist
Not used: this contract has Domains ui, data, web, cli.

## Edge cases
- The list is empty because no address was entered -> AC-003
- The Mac goes offline halfway through a file -> AC-012
- The disk is nearly full -> AC-007
- The download is stopped at 60% and started again -> AC-006
- "Exit" is chosen while a download runs -> AC-011
- The voice service is restarted while a download runs -> AC-011
- The download mark is tapped twice quickly -> AC-016
- The server sends a sign-in page with code 200 -> AC-014
- A file on the server is replaced after the list was written -> AC-009
- The model's folder is already there and empty -> AC-010
- The user's hand-installed Instant is in place -> AC-010
- Instant has no entry in the list -> AC-019
- The worker program is not installed beside the voice service -> AC-019
- Hugging Face asks for a sign-in for a private or gated model -> out-of-scope: only public models are listed; such a file fails as in AC-014 and the row shows "Failed"
- Two Macs or two users share one models folder -> out-of-scope: the app has one user and one models folder

## Out of scope
- Offering a downloaded model in the bar's list and running turns on it (piece 4). In this piece a downloaded added model only gets a row with a switch on the Models page.
- Free search of Hugging Face, and adding a model by typing an address (approved decision 3).
- Removing a downloaded model or its side folder (approved decision 5).
- A "Soon" row for a model that does not exist yet (approved decision 6).
- The listening and speaking models. They are not downloaded by this piece.
- Downloading a real model in any test or during the build.
- More than one download at a time, a speed readout and a time-left readout.
- Installing the new `leko-model-fetch` program beside the live app. It needs its own yes.
- Running the on-screen suites under `tests/ui/native/`; they run once at the end of the queue, only with the user's yes.

## Decisions
- Only a fixed list built into the app can be downloaded | approved decision 3; the app runs only models in its own file format | REVERSIBLE
- The real entries are the Hugging Face addresses the user gives; with none given the list ships empty and "Add model" shows "No models to add" | the addresses are not in the code or the notes | REVERSIBLE
- The sizes and checksums of real entries are read from Hugging Face's own file listing; no model file is downloaded to this Mac to get them | this Mac has about 2 GB free | REVERSIBLE
- The download runs in its own small program, `leko-model-fetch`, built from the background service's package in a new folder `daemon/src/model_fetch/` | that package already carries the web code, the bar's package may not gain any, and the program uses no memory when nothing downloads | REVERSIBLE
- The list is read by a new module `core/src/model_catalog/`, which both the worker and the voice service use | one reader, in the package that already reads the other spec files | REVERSIBLE
- A broken folder that is in the way is moved aside and kept | nothing of the user's is ever removed by the app | REVERSIBLE
- 1000 MB must stay free after a download | a full disk breaks other apps; the number is one constant | REVERSIBLE
- The limits are 15 seconds to connect and 30 seconds without a byte | long enough for a slow link, short enough that the ring never looks stuck | REVERSIBLE
- The hosts a redirect may lead to are checked against the headers of one small real file when this piece is built | Hugging Face serves large files from its own storage hosts | REVERSIBLE
- The percent travels as events and is not written to the settings file on every step | the file is written only when a download starts and ends | REVERSIBLE
- The hints are "No space", "Offline", "Failed" and "Unavailable" | one or two words, as the user asked for less text | REVERSIBLE
- Tests use a small web server written in the test itself on a loopback address, and a stand-in worker script for the voice side | no new package and no outside request | REVERSIBLE
- Proof is `cargo test --locked -p leko-core --lib model_catalog`, `cargo test --locked -p leko-daemon --test model_fetch`, `cargo test --locked -p leko-voice --test model_fetch_run --test model_bar_guard` and `cargo test --locked -p leko-pill --lib`, all into `target/ladder`, with a limit of 1800 seconds | fast tests with no screen and no outside request | REVERSIBLE
