# Contract: model-choice

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. This contract is piece 3 of 3 in the queue `model-bar`; the queue is opened with `/contract queue open model-bar`.

## Goal
The model picked in the bar is the one that decides what to do with each message: Instant (the on-device model, the default, needs no outside tool) or Claude, Gemini or Codex through the command-line tool already on this Mac. The choice is remembered, a missing tool cannot be picked, a slow or failing tool hands the turn to Instant, and no model can get around a sealed rule.

## Domains
Domains: data, cli
Verify-Timeout: 1800

## Acceptance criteria

### Who decides a turn
- AC-001: With Claude, Gemini or Codex picked and set up, every new typed or spoken message is handed to that tool first, also when Instant would have been sure, and a confident pick of one of the 6 action labels (`voice_rs/src/teacher/prompt.rs:43`) is carried out by the app's own real handler.
  - evidence: voice_rs/tests/model_choice/model_turn_tests.rs "a_picked_tool_is_asked_first_even_when_instant_is_sure"
  - breaker: The picked tool is only asked when Instant gives up, so picking Claude changes nothing the user can see.
- AC-002: A picked tool cannot get around a sealed rule: when its pick is to turn off or change a sealed rule, the rule file is the same byte for byte afterwards and the reply says the rule is sealed, exactly as with Instant.
  - evidence: voice_rs/tests/model_choice/model_turn_tests.rs "a_picked_tool_cannot_change_a_sealed_rule"
  - breaker: A path for picked turns writes the rule file without passing the rule check `allow_edit`.
- AC-003: Only an action label and its sentence are taken from the tool: when it sends a free-text answer, no pick, an unsure pick or a label that is not one of the 6, Instant decides the turn as it does today, and no words written by the tool are spoken or shown.
  - evidence: voice_rs/tests/model_choice/model_turn_tests.rs "a_reply_that_is_not_a_confident_pick_goes_to_instant_and_its_words_are_never_shown"
  - breaker: The tool's own text is read out as Maeve's reply, or an invented label reaches the handlers.
- AC-004: With Instant picked, this feature starts no tool at all, and the Teacher step works exactly as today (it is asked only when Instant gives up, within its own daily limit).
  - evidence: voice_rs/tests/model_choice/model_turn_tests.rs "instant_starts_no_tool_for_a_turn_it_can_decide"
  - breaker: Every message leaves the Mac even though the user never picked an outside model.
- AC-005: An answer to a question Maeve is waiting on (a typed or spoken answer, or a tapped chip) and an empty message never start the picked tool; Instant handles them as today.
  - evidence: voice_rs/tests/model_choice/model_turn_tests.rs "an_answer_to_an_open_question_never_starts_the_tool"
  - breaker: "Yes" to "Turn off News?" is sent to the tool as a new request and the open question is lost.

### A slow, failing or stopped tool
- AC-006: A tool that has not answered at the live time limit (`live_timeout_ms`, 8000 in `docs/spec/teacher_policy.toml:24`) is stopped together with its child processes, Instant decides the turn, and the reply starts with one short line that names the picked model and says Instant answered.
  - evidence: voice_rs/tests/model_choice/model_turn_tests.rs "a_slow_tool_is_cut_off_at_the_time_limit_and_instant_answers_and_says_so"
  - breaker: The turn hangs until the tool returns, the tool keeps running after the cut, or the user is not told who answered.
- AC-007: A tool that cannot be started, is signed out, ends with an error or sends a reply that cannot be read is handled the same way: Instant decides the turn and the reply starts with one short line saying so.
  - evidence: voice_rs/tests/model_choice/model_turn_tests.rs "a_tool_that_fails_hands_the_turn_to_instant_and_the_reply_says_so"
  - breaker: A signed-out tool makes every turn end in silence or an error card.
- AC-008: A new turn, or Esc, while the tool is still working stops the tool and its child processes; the stopped turn gets no reply and no "Instant answered" line.
  - evidence: voice_rs/tests/model_choice/model_turn_tests.rs "a_cancelled_turn_stops_the_tool_and_says_nothing"
  - breaker: A cancelled turn still speaks seconds later over the new one.
- AC-009: A turn decided by a picked tool, or handed back from one, writes nothing to the Teacher's own files: its daily count, its learned answers, its review queue and its health record are the same byte for byte before and after.
  - evidence: voice_rs/tests/model_choice/model_turn_tests.rs "a_picked_turn_leaves_every_teacher_file_as_it_was"
  - breaker: Ten Claude turns use up the Teacher's daily limit, or a picked turn saves a learned answer that Instant later replays.

### The saved choice
- AC-010: The words `model_instant`, `model_claude`, `model_gemini` and `model_codex` from the bar set the choice at once and save it as `chosenModel` in `pill-config.json` with a temp file and a rename that keeps every other key, unknown keys included; the choice is still there after a restart, and any other `model_` word is ignored.
  - evidence: voice_rs/src/model_choice/chosen_model.rs "a_pick_is_saved_with_every_other_key_kept_and_survives_a_restart"
  - breaker: Saving the choice drops the theme or the mute choice, or the app is back on Instant after every restart.
- AC-011: A config with no `chosenModel` (every install before this build, and a new install), a missing, empty or corrupt config, or a value that is not one of the four means Instant, and reading never overwrites the file.
  - evidence: voice_rs/src/model_choice/chosen_model.rs "a_config_without_a_choice_or_a_broken_config_means_instant"
  - breaker: An old config stops the voice service from starting, or a corrupt config is replaced with defaults.
- AC-012: The settings command takes `chosenModel` with exactly `instant`, `claude`, `gemini` or `codex`; any other value is refused with a message that names the 4 allowed values and writes nothing, the default is `instant`, and setting the same value twice changes nothing.
  - evidence: cli/src/daily_driver/pill_config.rs "chosen_model_defaults_to_instant_and_only_four_values_are_saved"
  - breaker: A typo such as `cluade` is saved and the strip shows an empty name.

### Which tools are set up
- AC-013: The voice service looks for the three tools with the finder it already has (`voice_rs/src/teacher/cli_finder.rs`) when it starts and each time a pick arrives, and saves the ones it found as the list `modelTools` in `pill-config.json`, again keeping every other key.
  - evidence: voice_rs/src/model_choice/model_tools.rs "the_found_tools_are_saved_as_a_list_and_a_missing_tool_is_left_out"
  - breaker: A tool installed after the app started never becomes pickable, or a missing tool is listed as set up.
- AC-014: A pick of a tool that is not found is refused and the choice stays as it was; a saved choice whose tool is no longer found when the voice service starts is set back to `instant`.
  - evidence: voice_rs/src/model_choice/model_tools.rs "a_pick_of_a_missing_tool_is_refused_and_a_saved_one_goes_back_to_instant"
  - breaker: The app starts on a tool that was removed and every message waits and then falls back.

### Record and guardrails
- AC-015: The decision log line of every turn names who decided it in `engine` (`claude`, `gemini` or `codex` when the tool's pick was carried out, `glide` when Instant decided, as today), and a turn handed back from a picked tool also carries `model_fallback` with the reason (`timeout`, `failed` or `no_pick`).
  - evidence: voice_rs/tests/model_choice/model_turn_tests.rs "the_decision_log_names_who_decided_and_why_a_turn_was_handed_back"
  - breaker: A wrong answer cannot be traced to the model that made it.
- AC-016: Every code file this piece adds or changes has at most 349 lines, no folder it touches holds more than 8 code files, no em dash or en dash appears in them, no file is deleted, `Cargo.lock` gains no package, and nothing under the protected paths is changed.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "the_model_choice_keeps_every_size_folder_dash_and_protected_path_rule"
  - breaker: `replies.rs` or `main.rs` (both at 348 lines) grows past the limit, or a package is added to call a tool.

## Checklist coverage
- DATA-1 -> criterion:AC-010
- DATA-2 -> criterion:AC-011
- DATA-3 -> criterion:AC-011
- CLI-1 -> criterion:AC-012
- CLI-2 -> out-of-scope: the settings command's own output and exit codes are not changed here; `chosenModel` is one more key it checks, and its refusal message is covered by AC-012
- CLI-3 -> criterion:AC-012

## Derived checklist
Not used: this contract has Domains data and cli.

## Edge cases
- The tool is slow and answers after the time limit -> AC-006
- The tool is installed but signed out -> AC-007
- The tool is removed while the app runs, between the pick and the next message -> AC-007
- The tool sends text that is not the expected reply, or an empty reply -> AC-007
- The tool sends a long free-text answer in place of a pick -> AC-003
- The user answers "yes" to a waiting question while Claude is picked -> AC-005
- A second message is sent while the tool is still working on the first -> AC-008
- The config file is half written by another program when the voice service reads it -> AC-011
- Two picks arrive one right after the other -> AC-010
- The tool tries to turn off a sealed rule -> AC-002
- The Teacher is switched off in `teacher.toml`, or names a different tool there (a picked model still works; the Teacher's own switch and tool are left as they are) -> AC-001
- The picked tool itself has no network -> AC-006
- The user's own plan for the tool runs out -> AC-007

## Out of scope
- Free chat with an outside model. A picked tool only picks one of the app's own actions.
- Letting a tool read or write files, run commands or see the screen.
- Showing which model answered inside each reply bubble, other than the one line after a slow or failed tool.
- A "custom" tool, a model picker inside one tool (which Claude model), and API keys. The app uses the tool as it is signed in on this Mac.
- Checking ahead of time whether a tool is signed in. The app knows a tool is found; a signed-out tool shows up as a failed turn.
- Any change to the Teacher: when it is asked, its daily limit, its learned answers and its review queue stay as they are.
- A first-time consent screen. The row's hint says the message is sent to the tool.
- Joining the work into the main version and installing it over the live app. Each needs its own yes.

## Decisions
- Picked turns reuse the Teacher's tool call (`voice_rs/src/teacher/cli_call.rs`), prompt and reply reader, with no new package | the app already starts `claude`, `codex` and `agy` (the Gemini tool) with a time limit and a process-group stop | REVERSIBLE
- The switch sits at one place, right before Instant's own decision step (`voice_rs/src/replies.rs:201`), which typed and spoken turns both pass | one seam to test; a block of `replies.rs` moves out first because the file is at 348 of 349 lines | REVERSIBLE
- A tool may pick from the Teacher's 6 action labels, not from every label Instant knows | those 6 are the ones the real handlers can act on from a tool's reply; anything else goes to Instant | REVERSIBLE
- When the tool answers properly but gives no usable pick, Instant decides with no extra line; the line "Instant answered" is only for a slow or failed tool | approved decision 6 names slow and failing; a line on every no-pick turn would be noise | REVERSIBLE
- Planned words of the line: "Claude took too long, so Instant answered." and "Claude did not answer, so Instant answered." (with Gemini or Codex in place of Claude), added to the reply wording spec and checked by the wording tests | short, names both models, no blame on the user | REVERSIBLE
- The line is spoken and shown like the rest of the reply, and follows the mute choice | it is part of the reply, not a new alert | REVERSIBLE
- An answer to a waiting question is always handled by Instant | the question flow needs short answers such as "yes" or "the second one" that a tool has no context for | REVERSIBLE
- Picked turns use the time limit and the tool commands of `docs/spec/teacher_policy.toml`, and ignore the Teacher's on or off switch and its `cli_backend` | the pick in the bar is its own choice and must work when the Teacher is off | REVERSIBLE
- Picked turns do not count against the Teacher's daily limit, save no learned answers, add nothing to its queue and do not change its health record | approved decision 8; only the 8 second limit applies | REVERSIBLE
- The choice and the list of found tools are saved in `pill-config.json` as `chosenModel` and `modelTools`, written the way `voice_rs/src/conversation/mute_setting.rs` writes `muteVoice` | the bar already watches that file, so no new channel is needed | REVERSIBLE
- What leaves the Mac for a picked turn is what the Teacher's request already holds (`voice_rs/src/teacher/prompt.rs:48-60`): the message, a short summary of active rules, the local time and weekday, and the names of running and mentioned apps | no new field is added to the request | REVERSIBLE
- New code goes in a new folder `voice_rs/src/model_choice/` with `chosen_model.rs` (read and save the choice), `model_turn.rs` (ask the picked tool, fall back to Instant) and `model_tools.rs` (which tools are found) | `teacher/` is one file from full, and each file name carries a word of the feature name | REVERSIBLE
- The `mute_on` and `mute_off` branch of `voice_rs/src/main.rs:249` becomes one call that handles the mute words and the model words | `main.rs` is at 348 of 349 lines, so the model words cannot get a branch of their own | REVERSIBLE
- The tests use the fake tool of `voice_rs/tests/live_teacher/harness.rs` from a new test folder `voice_rs/tests/model_choice/` | `live_teacher/` already holds 8 files, and a fake tool keeps the tests fast and offline | REVERSIBLE
- Proof is `cargo test --locked -p leko-voice --test model_choice --test model_bar_guard`, `cargo test --locked -p leko-voice --lib model_choice` and `cargo test --locked -p leko-cli pill_config`, all into `target/ladder`, with a limit of 1800 seconds | headless and offline; no real tool is started and nothing is sent anywhere by the tests | REVERSIBLE
