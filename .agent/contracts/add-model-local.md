# Contract: add-model-local

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Second of two contracts in the queue `add-model`. It follows the plan `add-model-plan-2026-12-24.md` and builds on `add-model-cloud`.

## Goal
On the "Add model" page the user can add a chat model that runs on this Mac: by its Hugging Face name (the app downloads it) or by picking a model file they already have. The app runs it with the llama.cpp program on this Mac and frees the memory when it is not used.

## Domains
Domains: data, ui, cli
Verify-Timeout: 1800

## Acceptance criteria

### Adding by Hugging Face name
- AC-001: The Add model page also shows "Hugging Face name" and "File on this Mac"; the first takes a name in the form owner/model or a pasted huggingface.co link, and anything else is refused with a plain line before a request is made.
  - evidence: ui/src/native/settings_pages/add_model/form/local_forms.rs "a_hugging_face_name_or_link_is_read_and_anything_else_is_refused"
  - breaker: A pasted link is taken as a name and the user is told the model does not exist.
- AC-002: The app picks one file of the model: a single GGUF file, the Q4_K_M one when there is one, else the largest that fits this Mac; the form shows its name and size, and nothing is downloaded until the user confirms.
  - evidence: daemon/tests/model_ask/hub_tests.rs "one_fitting_gguf_file_is_picked_and_shown_before_any_download"
  - breaker: A 6 GB download starts from a mistyped name with no question.
- AC-003: A model with no GGUF file, one split over several files, one that needs a Hugging Face login, one too big for this Mac's memory and one that does not fit the free disk space are each refused with their own plain line, and nothing is saved.
  - evidence: daemon/tests/model_ask/hub_tests.rs "each_kind_of_model_that_cannot_run_is_refused_with_its_reason"
  - breaker: The app downloads for ten minutes and then cannot run the model.
- AC-004: The download uses the existing download program with the exact version, size and checksum from the look-up; it shows the percent, can be stopped, keeps 1000 MB of disk free, and a file with a wrong checksum is never offered.
  - evidence: daemon/tests/model_fetch/added_entry.rs "an_added_model_is_fetched_by_version_size_and_checksum"
  - breaker: A damaged file is listed as ready.

### Adding a file
- AC-005: "File on this Mac" opens the Mac's file window for one .gguf file; a cancel changes nothing; the file is used where it is and is not copied, and a file that only has the name but not the inside of a GGUF file is refused.
  - evidence: daemon/tests/model_ask/hub_tests.rs "a_picked_file_is_checked_inside_and_used_where_it_is"
  - breaker: A renamed text file is added, and every message then falls back to Instant.
- AC-006: When the file was moved or its disk is not connected, the model shows as not ready and is not offered in the bar; it is ready again when the file is back.
  - evidence: voice_rs/tests/added_models/local_tests.rs "a_missing_file_makes_the_model_not_ready_until_it_is_back"
  - breaker: The bar offers a model that cannot start.

### Running
- AC-007: Picking a local model starts the runner; messages are answered through the harness; the runner stops when another model is picked, when the voice service ends in any way, and it lets go of the model's memory after 5 quiet minutes.
  - evidence: voice_rs/tests/added_models/local_tests.rs "the_runner_lives_only_while_its_model_is_picked"
  - breaker: After a crash of the app a runner keeps gigabytes of memory until the Mac restarts.
- AC-008: The runner listens only on this Mac's own address, asks for a password made new for each start, and is started with its web page and its own downloads switched off.
  - evidence: daemon/tests/model_ask/runner_tests.rs "the_runner_is_only_reachable_from_this_mac_with_its_password"
  - breaker: Another device on the network, or a web page in the browser, can use the model.
- AC-009: When llama.cpp is not on this Mac, the two local rows say "Needs llama.cpp" and add nothing; models that were already added show as not ready.
  - evidence: voice_rs/tests/added_models/local_tests.rs "without_llama_cpp_the_local_ways_say_so"
  - breaker: The user downloads 2 GB and nothing can run it.
- AC-010: A local model gets 20 seconds for an answer; when it is slower, or its answer cannot be read, Instant answers with the one line that names the model.
  - evidence: voice_rs/tests/added_models/local_tests.rs "a_slow_local_model_hands_the_turn_to_instant"
  - breaker: The first message after a pause always fails because the model is still loading.

### Lists and removing
- AC-011: A local model is listed under "Local" on the Models page and in the bar, and its Info page says "Runs on this Mac".
  - evidence: ui/src/native/settings_pages/one_model/info_lines.rs "an_added_local_model_reads_local_and_runs_on_this_mac"
  - breaker: The Info page says the message is sent to an outside service.
- AC-012: Removing a downloaded model moves its folder to the Trash; removing a model added from a file only takes it off the list and leaves the user's file where it is.
  - evidence: voice_rs/tests/added_models/local_tests.rs "removing_a_file_model_never_touches_the_users_file"
  - breaker: The user's own model file ends up in the Trash.
- AC-013: The list entries saved by the first contract still load, and a list with one bad local entry keeps the good ones and names the bad one in one line.
  - evidence: core/src/model_catalog/added_list.rs "a_bad_local_entry_is_named_and_the_rest_still_load"
  - breaker: Adding a local model makes the models added by key disappear.
- AC-014: The new words of `leko-model-ask` print a usage line and end with a non-zero code when used wrongly, and asking a model whose runner is not there ends with an error line and a non-zero code.
  - evidence: daemon/tests/model_ask/runner_tests.rs "the_local_words_print_usage_and_report_a_missing_runner"
  - breaker: The helper waits for ever for a runner that never starts.

## Checklist coverage
- DATA-1 -> criterion:AC-013
- DATA-2 -> criterion:AC-013
- DATA-3 -> criterion:AC-013
- UI-1 -> criterion:AC-003
- UI-2 -> criterion:AC-001
- UI-3 -> criterion:AC-011
- CLI-1 -> criterion:AC-014
- CLI-2 -> criterion:AC-014
- CLI-3 -> criterion:AC-014

## Derived checklist
Not used: this contract has Domains data, ui and cli.

## Edge cases
- A Hugging Face name with a typing mistake -> AC-003
- The connection drops halfway through the download -> AC-004
- The disk fills up during the download -> AC-004
- The user picks a file and then deletes it in Finder -> AC-006
- The voice service is stopped by force while the runner works -> AC-007
- Another program already uses the runner's port -> AC-008
- The model answers in broken JSON -> AC-010
- The first message after 5 quiet minutes -> AC-010
- llama.cpp is taken off the Mac later -> AC-009

## Out of scope
- Models in other formats (safetensors, MLX) and changing a model from one format to another.
- Models split over several files, models with pictures or sound, and models that need a Hugging Face login.
- Installing or updating llama.cpp for the user.
- Judging how well a small model picks tools: the app checks every request as it does for cloud models, and Instant answers when a reply is unusable.
- Running more than one local model at a time.
- Any change to Instant or its files.

## Decisions
- Local chat models run with the `llama-server` program that is already on this Mac | the app's own engine only runs Instant's format, and writing a second engine is weeks of work | REVERSIBLE
- Only GGUF files | it is the format llama.cpp runs | REVERSIBLE
- The app picks the file (Q4_K_M first) and shows its size | the user should not have to know the file names | REVERSIBLE
- A model file may be at most 40 percent of the Mac's memory (about 6.4 GB on 16 GB) | leaves room for other apps; the number is a guess and is checked with one real model | REVERSIBLE
- A picked file stays where it is | copying would use gigabytes twice | REVERSIBLE
- The runner is watched by the helper program, which ends it when the voice service goes away | no left-over process holding memory | REVERSIBLE
- 20 seconds for a local answer and 5 quiet minutes before the memory is freed | loading takes time; both numbers are checked with one real model | REVERSIBLE
- The form code of this part goes in `ui/src/native/settings_pages/add_model/form/` | the user said to keep the form folder for both parts | REVERSIBLE
- The live check uses SmolLM3 3B (1.9 GB, `ggml-org/SmolLM3-3B-GGUF`) and leaves it added | proves the whole way from name to answer; the user can remove it with a right-click | REVERSIBLE
