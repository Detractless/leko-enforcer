# Contract: greeting-to-model

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

First of eight contracts in the queue `talk-and-model-pages`.

## Goal
With Claude, Gemini, Codex or an added model picked, a hello, a thanks, an "ok" or an "are you there" is answered by that model in its own words. With Instant picked nothing changes.

## Domains
Domains: none

## Acceptance criteria
- AC-001: With a model other than Instant picked, "hi" is answered by that model, and the log row of the turn names that model.
  - evidence: voice_rs/tests/model_choice/greeting_turn_tests.rs "a_greeting_goes_to_the_picked_model_and_the_row_names_it"
  - breaker: "Hi" gets the pre-written "Hey. What do you need?" although Claude is picked.
- AC-002: "thanks", "ok" and "are you there" also go to the picked model.
  - evidence: voice_rs/tests/model_choice/greeting_turn_tests.rs "a_thanks_an_ok_and_a_presence_check_go_to_the_picked_model"
  - breaker: The model asks "Should I add it?", the user types "ok", and a pre-written "Sure thing." answers.
- AC-003: With Instant picked, a hello still gets one of the pre-written lines at once.
  - evidence: voice_rs/tests/model_choice/greeting_turn_tests.rs "instant_keeps_its_pre_written_greeting"
  - breaker: Instant's hello goes to the router and comes back as "I did not get that."
- AC-004: When the picked model fails, is too slow or is no longer in the list, the user gets the pre-written line, with the one line in front that says which model answered.
  - evidence: voice_rs/tests/model_choice/greeting_turn_tests.rs "a_failed_model_falls_back_to_the_pre_written_line_with_its_lead"
  - breaker: A hello gets no answer at all while Claude is signed out.
- AC-005: While Leko waits for an answer from the user (an open question, an unfinished draft), "ok" is handled as before this change and the model gets no request.
  - evidence: voice_rs/tests/model_choice/greeting_turn_tests.rs "an_answer_to_a_waiting_question_is_not_sent_to_the_model"
  - breaker: "ok" to "Delete this rule?" is sent to Claude and the waiting question is lost.
- AC-006: The cloud models are told to answer a hello or a thanks in one short friendly sentence.
  - evidence: voice_rs/tests/harness_chat/talk_tests.rs "the_cloud_request_says_how_to_answer_a_hello"
  - breaker: Claude answers "Hi" with "I only help with Leko."

## Checklist coverage
Not used: this contract has Domains none.

## Derived checklist
- D-1: The picked model is asked only for a new message, never for an answer the app waits on -> criterion:AC-005
- D-2: A model that fails still ends the turn with an answer -> criterion:AC-004
- D-3: What Instant says does not change -> criterion:AC-003
- D-4: Every turn writes one log row that names who answered -> criterion:AC-001
- D-5: No new spoken sentence is written in Rust; the fallback uses the lines that exist -> criterion:AC-004
- D-6: The model is told how to answer, so a hello is not refused -> criterion:AC-006

## Edge cases
- "Hi Maeve!" with capital letters and marks -> AC-001
- The picked model was removed from the list, or its answer is cut off halfway -> AC-004
- "ok" while a question is waiting -> AC-005
- An empty message or only marks -> out-of-scope: no model is asked for it today and that stays

## Out of scope
- Light and dark mode words, word-meaning questions, browser guard questions and "undo" are still answered by the app itself.
- Changing the pre-written lines.
- Making cloud models answer faster.
- Changing the local model's instructions. If the live check shows a stiff answer from the local model, it is reported and left for its own change.

## Decisions
- All three lists (hello, "are you there", thanks and ok) go to the picked model | an "ok" after the model's own question has to reach the model | REVERSIBLE
- On failure the pre-written line is used, with the usual "took too long" line in front | a hello must always get an answer | REVERSIBLE
- A hello is slower with a model picked | the model writes it; the live check measures the seconds for the local model and reports them | REVERSIBLE
- Live check after the build: "hi", "thanks" and "are you there" to the local model on a test copy of a rules file | nothing leaves the Mac | REVERSIBLE
- The file `voice_rs/src/replies.rs` stays under 350 lines and `voice_rs/src/main.rs` stays at 348 | the size pins of the repo | REVERSIBLE
