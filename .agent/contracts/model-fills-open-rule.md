# Contract: model-fills-open-rule

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
While a new rule is being made, one spoken sentence can fill everything it says: the app or site, the schedule, the name, and "no pass, no seal" is heard as a refusal and never as a command. Fixed code does this for every model; when a cloud model is picked, a full sentence goes to that model with the rule so far, the waiting question and the installed app names, and fixed code checks what comes back and takes over when the model is slow or fails.

## Domains
Domains: web
Verify-Timeout: 900

Build order: part A (AC-001 to AC-006, fixed code, existing files only) first, then part B (AC-007 to AC-016).
App names in tests are made up ("Sketchpad"). No test makes a real cloud call: part B uses the scripted model of `voice_rs/tests/harness_chat/lab.rs`.

## Acceptance criteria
- AC-001: At the target question and at the app-kind question, a sentence with a choice word and an app name ("use my sketch pad application", "specific apps, I just want sketch pad") puts Sketchpad in the rule and opens the schedule question; the list of all apps is not shown.
  - evidence: voice_rs/tests/ladder_guard/spoken_answers.rs "an_app_named_with_a_choice_word_is_picked_and_the_app_list_is_skipped"
  - breaker: The choice word matches and the rest of the sentence is thrown away, so the full app list is shown.
- AC-002: A one-word app name said as two or three words ("sketch pad") is found anywhere in a sentence; an app name shorter than 5 letters, and two words that only together look like a short name, are not found this way.
  - evidence: voice_rs/tests/app_catalog/main.rs "a_one_word_app_name_said_as_two_words_is_found_in_a_sentence"
  - breaker: The split name is found only within three words of the word "app", or a short name matches by accident.
- AC-003: At the schedule question "all the time", "always", "forever", "permanently", "indefinitely", "around the clock" and "24 7" each give an always-on rule; "not all the time" and "not always" do not.
  - evidence: voice_rs/tests/ladder_guard/spoken_answers.rs "all_the_time_and_its_neighbours_mean_always_on_but_not_after_not"
  - breaker: "all the time" is not on the list, so the sentence falls through to the rule-change reader.
- AC-004: "no pass", "no seal", "without a pass", "without a seal" and "don't seal it" never start a pass or a seal and never ask "Which rule?": not at an open question, not on the card after a new rule, not in a sentence that falls through to the rule-change reader. "Add Seal" and "add a pass" still start their steps.
  - evidence: voice_rs/tests/ladder_guard/spoken_answers.rs "no_pass_and_no_seal_never_start_a_pass_or_a_seal"
  - breaker: The single word "pass" or "seal" anywhere in a sentence counts as a command, the opposite of what was said.
- AC-005: A name said together with the schedule ("every weekday 9 to 5, call it Work") is kept and the name question is skipped; "name it something default", "default name", "anything" and "whatever" give the default name ("Rule 001"), never a rule called "something default".
  - evidence: voice_rs/tests/ladder_guard/spoken_answers.rs "a_name_said_with_the_schedule_is_kept_and_default_means_the_default_name"
  - breaker: The name is dropped and asked again, or the words "something default" become the rule's name.
- AC-006: With the on-device model picked: after "yes" to the first-rule offer, the two sentences "use my sketch pad application" and "all the time, no pass, no seal, name it something default" leave one open question (what happens when the app is opened); one answer later the ready-to-save card shows Sketchpad, always on and the default name, and the rules file is still the same byte for byte.
  - evidence: voice_rs/tests/ladder_guard/spoken_answers.rs "two_sentences_and_one_answer_reach_the_ready_to_save_card"
  - breaker: The session ends in "Which rule? Nothing changed" as it did on 2026-12-27.
- AC-007: With a cloud model picked and a new rule open and not saved, a message of four words or more that is not a button of the open question goes to the model; a button, a plain yes, no, save or cancel, an empty message, a message of up to three words, and any words at the name question do not.
  - evidence: voice_rs/tests/model_drafts/open_rule_tests.rs "a_full_sentence_at_an_open_rule_goes_to_the_cloud_model_and_short_answers_do_not"
  - breaker: The cloud model is never asked while a rule is open, or it is asked for every button press and the form turns slow.
- AC-008: That request holds the rule so far (targets, schedule, name, open-app choice), the id of the waiting question with its button names, and the names of the installed apps; it holds no file path and no app id.
  - evidence: voice_rs/tests/model_drafts/open_rule_tests.rs "the_request_holds_the_rule_so_far_the_waiting_question_and_app_names_only"
  - breaker: The model is asked blind and has to guess app names, or paths and app ids leave the Mac.
- AC-009: One `add_rule` reply can set apps or sites, the schedule, the name (a given name or the default name) and the open-app choice (close or minimize) together; the ready-to-save card then shows all of them.
  - evidence: voice_rs/tests/model_drafts/open_rule_tests.rs "one_reply_fills_target_schedule_name_and_the_open_app_choice"
  - breaker: Only the first field is used and the user is asked for the rest again.
- AC-010: A field the model did not send keeps what the user had already answered; a field it sent replaces that field only.
  - evidence: voice_rs/tests/model_drafts/open_rule_tests.rs "a_field_the_model_did_not_send_keeps_the_users_answer"
  - breaker: The model's reply starts a fresh rule and the app picked two messages ago is gone.
- AC-011: When the model passes the time limit, fails, or sends a reply that cannot be used, fixed code reads the same message and gives the result it gives with the on-device model picked, and the line that says who answered is shown.
  - evidence: voice_rs/tests/model_drafts/open_rule_tests.rs "a_slow_failed_or_unusable_reply_falls_back_to_the_fixed_reader"
  - breaker: A timeout loses the message, or drops the open rule.
- AC-012: With the on-device model picked, the gate and the request are the same as before this contract: no rule so far, no waiting question and no app names in its request, and a full sentence at an open rule is read by fixed code.
  - evidence: voice_rs/tests/model_drafts/open_rule_tests.rs "the_on_device_model_is_asked_exactly_as_before"
  - breaker: The small model gets a longer request it was never tested with.
- AC-013: Nothing is saved before Save Rule: after every merge the rules file is the same byte for byte, and the same sentence sent twice does not add an app or a site twice.
  - evidence: voice_rs/tests/model_drafts/open_rule_tests.rs "nothing_is_saved_before_save_rule_and_a_repeat_adds_nothing_twice"
  - breaker: A merged reply saves the rule at once, or a repeated sentence doubles the target.
- AC-014: An app name from the model that matches no installed app, or matches two, is refused: the rule so far is unchanged and the open question is asked again.
  - evidence: voice_rs/tests/model_drafts/open_rule_tests.rs "an_app_name_that_is_not_installed_is_refused_and_the_question_stays_open"
  - breaker: The unknown name is dropped without a word and a rule with no target moves on.
- AC-015: A question in the middle ("what is a seal exactly?") is answered in words and the same question of the form is still waiting afterwards, with the rule so far unchanged.
  - evidence: voice_rs/tests/model_drafts/open_rule_tests.rs "a_question_in_the_middle_is_answered_and_the_rule_stays_open"
  - breaker: A reply with no tool call closes the form and the rule so far is lost.
- AC-016: With a cloud model picked, the session of AC-006 reaches the same open-app question in the same two sentences, and one sentence that names the app, the schedule, the name and "close it" reaches the ready-to-save card in one message.
  - evidence: voice_rs/tests/model_drafts/open_rule_tests.rs "the_session_with_a_cloud_model_fills_every_field_it_hears"
  - breaker: The cloud model path is slower in messages than fixed code, or needs one message per field.

## Checklist coverage
- WEB-1 -> criterion:AC-011
- WEB-2 -> criterion:AC-014
- WEB-3 -> criterion:AC-013

## Derived checklist
Not used: the domain is web.

## Edge cases
- An empty message, or one of up to three words, while a rule is open -> AC-007
- The model names an app that is not installed, or one name that fits two apps -> AC-014
- The model answers after the time limit, or the call fails half-way through a rule -> AC-011
- "not all the time" at the schedule question -> AC-003
- The same sentence is sent twice -> AC-013
- A question is asked in the middle of the form -> AC-015
- A model reply written before this contract, with no name and no open-app choice -> AC-010
- A sentence that swaps the target ("forget that app, use another one") while a cloud model is picked -> out-of-scope: a sent field replaces that field and the ready-to-save card shows the result; taking one target out of several by voice stays with the fixed reader that does it today
- Leko is closed while the rule waits -> out-of-scope: the rule so far lives only in the talk, so nothing was saved; that is the safe side

## Out of scope
- Edit cards and yes or no questions (such as the delete question) stay with fixed code; no model is asked there.
- The model does not write the words of any card; the fixed lines stay.
- No tool adds a pass or a seal in the same message as a new rule; a new rule has neither until one is added after saving.
- The "Add Seal" and "Add Pass" buttons stay on the card after a new rule, also after "no pass, no seal".
- The request file of the on-device model (`voice_rs/dialogue/local_model_request.json`) is not changed.
- The 20 voice checks that failed before this contract are not fixed here; the pass mark is no new failure.
- No on-screen test: nothing on screen changes shape.

## Decisions
- One contract for both parts, part A built first | part B's fallback is part A, and part A alone already fixes the session of 2026-12-27 for every model | REVERSIBLE
- A message of up to three words stays with fixed code | a bare app name or "one hour" must stay instant; the cloud call can take up to 8 seconds; the line is one number | REVERSIBLE
- The installed app names go to the cloud model on every ask, names only | without them the model guesses names and is refused; paths and app ids are never needed | REVERSIBLE
- No new tool: `add_rule` gets an optional name and an optional open-app choice, and adds to the open rule when one is open | one more tool is one more thing to get wrong, and old replies keep working | REVERSIBLE
- A field the model sends replaces that field; a field it does not send stays | the user's earlier answers must survive, and the ready-to-save card shows every field before Save | REVERSIBLE
- "no pass" and "no seal" store nothing | a new rule has neither; the fix is to stop asking | REVERSIBLE
- The part of `voice_rs/src/harness/model_reply.rs` that reads tool calls moves to a new file before any field is added | the file is 347 of 349 lines; a move first keeps the on-device path provably the same | REVERSIBLE
- The test `an_open_question_or_an_offered_button_never_starts_the_tool` keeps its name and body | tests are not renamed here; it still passes because it uses buttons and one-word answers, and AC-007 states the new rule next to it | REVERSIBLE
