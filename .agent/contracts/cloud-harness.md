# Contract: cloud-harness

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. It follows the approved plan `harness-plan-2026-12-24.md` (the user's "yes" on 2026-12-24) and is opened with `/contract open cloud-harness`.

## Goal
With a cloud model picked (Claude, Gemini or Codex through its command-line tool), the user can talk freely about their setup: the model answers in its own words and may ask the app to run tools from a fixed list (see usage, explain a word, add a rule, change a rule, seal, pass, Pomodoro, delete). The app owns the loop: it checks every value, runs each tool on the same guarded paths Instant uses, and reports what really happened, so no model can get around a seal. Instant stays as it is.

## Domains
Domains: data
Verify-Timeout: 1800

## Acceptance criteria

### Free answers and read tools
- AC-001: With a cloud model picked, a new message whose reply holds words and no tool is answered with the model's own words, shown once and unchanged (one line, at most 1200 characters).
  - evidence: voice_rs/tests/harness_chat/answer_tests.rs "a_free_answer_with_no_tool_is_shown_as_it_is"
  - breaker: The model's words are dropped and Instant answers every message, so picking a cloud model changes nothing the user can see.
- AC-002: A reply that is plain sentences with no JSON object at all is also shown as the answer.
  - evidence: voice_rs/tests/harness_chat/answer_tests.rs "a_plain_prose_reply_is_shown_as_the_answer"
  - breaker: A model that forgets the reply shape makes every turn fall back to Instant.
- AC-003: When the reply asks only for read tools (`see_usage`, `explain_word`), the app runs them, asks the model one more time with the real results, and shows the model's final words; when that second ask is slow or fails, the app's own result lines are shown. A message never causes more than 2 asks.
  - evidence: voice_rs/tests/harness_chat/answer_tests.rs "a_read_tool_gets_one_more_ask_with_the_real_result_and_never_a_third"
  - breaker: The model's guess at the usage numbers is shown, or a model that keeps asking for tools loops for a minute.

### Changes
- AC-004: "Add a rule" works: an `add_rule` call with sites and a schedule creates that rule in the rules file, and the reply is the app's own "rule added" words with its buttons, not the model's words.
  - evidence: voice_rs/tests/harness_chat/change_tests.rs "an_add_rule_call_creates_the_rule_and_the_app_reports_it"
  - breaker: The model says "Done, I added it" and no rule exists.
- AC-005: A change tool that names an unsealed rule by its id (`turn_rule`, `rename_rule`, `set_schedule`, `add_sites`, `remove_sites`) changes that rule in the rules file, and the reply is the app's own outcome line; on a turn that asked for a change the model's own words are never shown.
  - evidence: voice_rs/tests/harness_chat/change_tests.rs "a_change_by_rule_id_changes_the_rule_and_the_app_reports_it"
  - breaker: The change lands on a different rule, or the model's claim is shown in place of the real outcome.
- AC-006: `seal_rule`, `ask_pass` and `start_pomodoro` give the same words and the same saved result as the spoken commands "seal", "pass" and "start pomodoro" give for the same rule.
  - evidence: voice_rs/tests/harness_chat/change_tests.rs "seal_pass_and_pomodoro_by_id_match_the_spoken_commands"
  - breaker: A second, weaker way to grant a pass or start a session exists only for cloud models.
- AC-007: Delete waits for the app's own yes: a `delete_rule` call removes nothing and the reply is the app's own question; a "yes" that follows is handled by Instant with no tool started and removes the rule, and a "no" keeps it.
  - evidence: voice_rs/tests/harness_chat/change_tests.rs "delete_waits_for_the_apps_own_yes"
  - breaker: One model reply deletes a rule with no question to the user.

### What is refused
- AC-008: A sealed rule cannot be lifted or deleted, whatever the model sends: for a rule under a countdown seal, calls to turn it off, delete it, remove its sites or give it a new schedule leave the rules file the same byte for byte, and each reply says the rule is sealed.
  - evidence: voice_rs/tests/harness_chat/refusal_tests.rs "a_sealed_rule_cannot_be_lifted_or_deleted_whatever_the_model_sends"
  - breaker: A harness path writes the rules file without passing the rule check `allow_edit`.
- AC-009: An unknown tool, an unknown key, or a bad value (a site that is not a host name, 0 minutes, day 9, a start equal to the end, a rule id that is not in the list, an app name that matches no installed app or more than one, more than 3 calls) is refused: nothing runs, the rules file is the same byte for byte, and Instant answers with the line that the model did not answer.
  - evidence: voice_rs/tests/harness_chat/refusal_tests.rs "an_unknown_tool_or_a_bad_value_is_refused_and_nothing_changes"
  - breaker: A made-up tool name or a half-valid call reaches a handler and changes a rule.
- AC-010: A reply is checked as a whole before anything runs: one bad call stops every call in that reply, and `add_rule` or `delete_rule` is only accepted as the single change of its reply.
  - evidence: voice_rs/tests/harness_chat/refusal_tests.rs "one_bad_call_stops_every_call_of_the_reply"
  - breaker: The first call runs and the second is refused, so the user is left with half a change and no clear report.
- AC-011: With a rules file that cannot be read, any change tool is answered with the app's own line that the rules cannot be read, and the file is the same byte for byte afterwards.
  - evidence: voice_rs/tests/harness_chat/refusal_tests.rs "an_unreadable_rules_file_is_reported_and_left_alone"
  - breaker: A corrupt rules file is replaced by a new one that holds only the rule the model asked for.

### The talk and what leaves the Mac
- AC-012: The last 6 messages of the talk are sent along as `talk` so "turn that one off" can be understood; after 15 quiet minutes the talk is empty, it lives only in the running app (a new start has none), and nothing of it is sent while Instant is picked.
  - evidence: voice_rs/tests/harness_chat/talk_tests.rs "the_talk_is_remembered_and_forgotten_after_15_minutes"
  - breaker: Every message is treated as the first, or a talk from yesterday is sent with a new question.
- AC-013: The request holds exactly `message`, `talk`, `rules`, `time` and `weekday` (plus `results` on the second ask); each rule holds only `id`, `name`, `on`, `target`, `schedule`, `seal` and `pass`; at most 40 rules are sent; the list of running apps and the list of installed apps are never sent.
  - evidence: voice_rs/tests/harness_chat/answer_tests.rs "only_the_allowed_fields_are_sent"
  - breaker: The names of every app the user has open are sent to an outside service with each message.
- AC-014: The Info line of a cloud model says what is sent: "Your message and your rules are sent to" followed by the model's name, and the longest such line still fits the bar.
  - evidence: ui/src/native/settings_pages/one_model/info_lines.rs "get_info_shows_kind_state_and_where_the_message_goes_for_each_model_and_state"
  - breaker: The app sends the rule list while the Info page still says only the message is sent.

### Who answers a turn
- AC-015: An answer to a question the app is waiting on, a tap or the spoken words of a button offered after a new rule ("seal it", "add pass", "undo", "show rules") and an empty message never start the tool; any other message after a new rule goes to the picked cloud model.
  - evidence: voice_rs/tests/harness_chat/talk_tests.rs "an_open_question_or_an_offered_button_never_starts_the_tool"
  - breaker: "Yes" to "Delete the rule for News?" is sent to the model as a new request, or after one added rule every later message goes to Instant.
- AC-016: A tool that is slow (not done at `live_timeout_ms`, 8000), cannot be started, is signed out, ends with an error or sends a reply that cannot be read hands the turn to Instant, and the reply starts with the one line that names the model and says Instant answered.
  - evidence: voice_rs/tests/harness_chat/fallback_tests.rs "a_slow_or_failed_tool_falls_back_to_instant_with_the_lead_line"
  - breaker: A signed-out tool makes every turn end in silence.
- AC-017: A new turn or Esc while the tool is working stops the tool and its child processes; the stopped turn says nothing and changes nothing.
  - evidence: voice_rs/tests/model_choice/model_turn_tests.rs "a_cancelled_turn_stops_the_tool_and_says_nothing"
  - breaker: A cancelled turn still adds a rule seconds later.
- AC-018: With Instant picked, no tool is started and Instant decides as before this feature.
  - evidence: voice_rs/tests/model_choice/model_turn_tests.rs "instant_starts_no_tool_for_a_turn_it_can_decide"
  - breaker: Messages leave the Mac although the user never picked an outside model.
- AC-019: The answer of the Gemini tool is read whether its text sits on the result event or one level down under the event's name.
  - evidence: voice_rs/tests/live_teacher/main.rs "a_stream_result_is_read_on_the_event_or_one_level_down"
  - breaker: Gemini answers and the app reports "did not answer" on every turn.

### Record and guardrails
- AC-020: The decision log line of a turn answered through the harness names the model in `engine`, has `path` set to `harness`, and lists the number of asks and the names of the tools asked for; a turn handed back to Instant carries `model_fallback` with the reason.
  - evidence: voice_rs/tests/harness_chat/fallback_tests.rs "the_log_names_the_model_the_asks_and_the_tools"
  - breaker: A wrong change cannot be traced to the model reply that asked for it.
- AC-021: No file under `voice_rs/src/harness/` saves the rules file or calls `allow_edit(`, `save_pass_state(`, `save_usage_state(` or `reset_engagement(` itself, and none names a cloud service; every harness file and harness test file has at most 349 lines, neither folder holds more than 8 files, and none has an em dash or en dash.
  - evidence: voice_rs/tests/harness_chat/source_scan.rs "no_harness_file_saves_a_rule_or_calls_the_rule_check_itself"
  - breaker: A later edit adds a direct save inside the harness, and the seal promise then rests on the model behaving.

## Checklist coverage
- DATA-1 -> criterion:AC-021
- DATA-2 -> criterion:AC-011
- DATA-3 -> out-of-scope: this feature adds no data file and changes no saved format; the rules file and `pill-config.json` are read and written by the code that already does so

## Derived checklist
Not used: this contract has Domain data.

## Edge cases
- The model says "Done, I turned it off" and sends no tool -> out-of-scope: the app cannot tell a false claim from an honest sentence; the prompt forbids it, and a turn that does send a change tool never shows the model's words (AC-005)
- The model sends a rule id that was deleted a moment ago -> AC-009
- The model sends `delete_rule` together with `turn_rule` -> AC-010
- The model asks for a tool again in its second reply -> AC-003
- The model wraps its JSON in a code fence or adds a sentence before it -> AC-001
- The model sends text with braces that is not valid JSON and holds the word "tools" -> AC-009
- The model tries to turn off a sealed rule by removing its only site -> AC-008
- The user says "seal it" right after a rule was added through the model -> AC-015
- The user comes back after 20 minutes and says "turn that one off" -> AC-012
- The rules file is corrupt when the model asks to add a rule -> AC-011
- The tool is signed out -> AC-016
- A second message is sent while the tool is still working -> AC-017
- The user has more than 40 rules -> AC-013
- An app name such as "chrome" matches two installed apps -> AC-009

## Out of scope
- "Add model" by API key, Hugging Face name, local file or a custom command-line tool (Build 2).
- Showing the answer word by word while it is written.
- A cloud model changing app settings (theme, mute, the picked model), reading files, running commands or seeing the screen.
- Sending the list of running apps, usage numbers the user did not ask for, files or passwords.
- Any change to Instant, to the Teacher (its daily limit, learned answers, review queue) or to the rule check itself.
- A new way to save a rule: every change goes through code that already exists.
- Saving the talk to disk or keeping it across a restart.
- Lifting a seal, starting an unlock or changing a penalty through a cloud model.
- Checking that the model's free words are true.

## Decisions
- The harness replaces the "choose 1 of 6 actions" mode for cloud models (criteria AC-001 and AC-003 of the closed contract `model-choice`); its tests in `voice_rs/tests/model_choice/model_turn_tests.rs` are updated to the new behaviour | approved decision 3: a cloud model is free-form with tools, not a decision model | REVERSIBLE
- The app owns the tool loop and the model answers in one fixed shape, `{"say": words, "tools": [0 to 3 calls]}`, read from the tool's plain text output | approved decision 4; works the same for all three command-line tools, which run with their own tools switched off | REVERSIBLE
- On a turn that asks for a change, the app's own outcome lines are the reply and there is no second ask; only read tools get a second ask | the plan said the model writes the final words after a tool; for changes the app's words keep the promise that the report is true, and the wait is halved | REVERSIBLE
- A bad reply or a refused call hands the turn to Instant with the "did not answer" line and no extra wording | reuses the fallback the user already knows; no new line to learn | REVERSIBLE
- Delete reuses the app's own question (`confirm_delete` in `voice_rs/dialogue/maeve.toml`) and Instant's handling of the yes | approved decision 2; no dialogue text changes, so the dialogue hash stays the same | REVERSIBLE
- The rule list goes to the picked cloud service; the running-app list does not | approved decision 1, and an app is only resolved on the Mac from a name the model sends | REVERSIBLE
- The talk is the last 6 messages, kept in memory for 15 minutes | approved decision 5 | REVERSIBLE
- New code goes in a new folder `voice_rs/src/harness/` with 7 files (`mod.rs`, `chat_prompt.rs`, `rule_lines.rs`, `model_reply.rs`, `tool_run.rs`, `chat_loop.rs`, `talk_memory.rs`); the switch stays in `voice_rs/src/model_choice/model_turn.rs` | `model_choice/` and `teacher/` are near their folder limit, and each file has one job | REVERSIBLE
- Changes by rule id use a new entry `seal_gate::by_id` that calls the same gate, pass and Pomodoro code as the spoken path, with no way to delete | one guarded door for the harness, and the count of save sites stays the same | REVERSIBLE
- The instructions to the model live in code, not in `docs/spec/teacher_policy.toml` | the policy file and its hashes stay as they are; the time limit and the tool commands still come from it | REVERSIBLE
- The tests use the fake tool of `voice_rs/tests/live_teacher/harness.rs` from a new test folder `voice_rs/tests/harness_chat/` (8 files) | `live_teacher/` already holds 8 files; a fake keeps the tests fast and offline | REVERSIBLE
- Proof is `cargo test --locked -p leko-voice --test harness_chat --test model_choice --test live_teacher` and `cargo test --locked -p leko-pill info_lines`, all into `target/ladder`, with a limit of 1800 seconds; the 3 live runs with real tools use made-up sentences on a test copy of a rules file | headless and offline for the locked proof; the live runs send no private details | REVERSIBLE
