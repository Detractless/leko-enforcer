# Contract: model-hears-everything

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
With a cloud model picked, the model reads every typed or spoken message on every question and card, so a question is answered and never taken for a command. Fixed code acts by itself only on the exact words of a shown button, a plain yes, no or cancel, and "undo"; it checks every reply of the model, and it follows the same rule when it answers for Instant or as the fallback.

## Domains
Domains: web
Verify-Timeout: 900

Build order: part A (AC-001 to AC-012) is the cloud path, part B (AC-013 to AC-018) is fixed code for Instant and for the fallback. AC-019 and AC-020 guard the tests of the closed contract `model-fills-open-rule`.

"A sentence" below means a message that is not the exact words of a shown button, not a plain yes, no or cancel, not "undo" and not empty. The eleven waiting states are: the kind question, the pick of a site or an app, the schedule question, the when-opened question, the name question, the review card, the saved-rule card, the pass kind question, the seal choice, the last seal confirm and the last delete confirm.

## Acceptance criteria

Part A, a picked cloud model:
- AC-001: On the review card, a question that names a seal and a pass after a lead-in word ("Now what is a pass versus a seal?") is sent to the model, its answer is shown, no rule is saved and the review card still waits.
  - evidence: voice_rs/tests/model_drafts/hears_all_tests.rs "a_question_on_the_review_card_is_answered_and_nothing_is_saved"
  - breaker: the word "seal" inside the question saves the rule and opens the seal card.
- AC-002: In each of the eleven waiting states a sentence gives exactly one ask, and when the model answers in words only, the rule so far and the saved rules are unchanged and the same question or card waits.
  - evidence: voice_rs/tests/model_drafts/hears_all_tests.rs "every_waiting_state_sends_a_sentence_to_the_model_and_keeps_waiting"
  - breaker: one waiting state is still read by fixed code first, or an answer in words closes the card.
- AC-003: The exact words of a shown button, a plain yes, a plain no, a plain cancel, "undo" and an empty message give 0 asks and do what they do today.
  - evidence: voice_rs/tests/model_drafts/hears_all_tests.rs "button_words_and_a_plain_yes_no_or_cancel_never_reach_the_model"
  - breaker: a tap or a plain yes waits on the cloud model.
- AC-004: In each of the eleven waiting states the request holds the waiting question and the names of its buttons, and it holds no file path and no app id.
  - evidence: voice_rs/tests/model_drafts/hears_all_tests.rs "the_request_names_the_waiting_question_and_its_buttons_and_no_path_or_app_id"
  - breaker: the model is asked without knowing what waits, or a path or app id leaves the Mac.
- AC-005: At the name question, "you pick" and "whatever sounds good to you" lead to the default name when the model says the app should choose, and no rule gets those words as its name.
  - evidence: voice_rs/tests/model_drafts/hears_all_tests.rs "a_you_choose_answer_at_the_name_question_gives_the_default_name"
  - breaker: the name question is kept from the model and the words become the name.
- AC-006: A `press` of a shown button does exactly what a tap on it does: "save it and add a seal" on the review card, answered by a press of Add Seal, leaves the same saved rule and the same open card as the tap.
  - evidence: voice_rs/tests/model_drafts/press_tests.rs "a_pressed_button_does_exactly_what_a_tap_does"
  - breaker: `press` runs its own copy of the behaviour and the result differs from a tap.
- AC-007: A `press` of a button that is not shown, with an unknown name, with an empty name or with no card open changes nothing, and the same question or card waits.
  - evidence: voice_rs/tests/model_drafts/press_tests.rs "a_press_of_a_button_that_is_not_shown_changes_nothing"
  - breaker: a made-up button name saves, drops or seals something.
- AC-008: A reply with two presses, and the same reply given again, act once at most: one rule is saved, never two.
  - evidence: voice_rs/tests/model_drafts/press_tests.rs "a_second_press_never_does_it_twice"
  - breaker: a repeated press saves the rule twice.
- AC-009: A model can not finish a seal or a delete: its press of the last seal confirm or the last delete confirm is refused, nothing is sealed or deleted and the card waits, while a tap or a plain yes still finishes it.
  - evidence: voice_rs/tests/model_drafts/press_tests.rs "a_model_can_not_press_the_last_seal_or_delete_confirm"
  - breaker: a misread sentence seals a rule, which can not be undone.
- AC-010: When the model is slower than the limit, fails or sends an unusable reply on the name question, the review card or the saved-rule card, fixed code answers with the line that says the model took too long, and a question saves nothing.
  - evidence: voice_rs/tests/model_drafts/hears_all_tests.rs "a_slow_or_failed_model_on_a_card_falls_back_and_a_question_saves_nothing"
  - breaker: the fallback takes the word "seal" in a question for a command, or the card hangs with no reply.
- AC-011: The turn log row of a turn that asked a model holds `ask_ms`, one whole number of milliseconds for each ask.
  - evidence: voice_rs/tests/model_drafts/hears_all_tests.rs "the_turn_log_holds_the_wait_of_each_ask_in_milliseconds"
  - breaker: the wait can not be seen, so a slow card can not be told from a broken one.
- AC-012: With an on-device added model the same sentences give the same asks and the same request as before this contract, and with Instant they give 0 asks.
  - evidence: voice_rs/tests/model_drafts/hears_all_tests.rs "an_on_device_model_and_instant_are_asked_exactly_as_before"
  - breaker: the new gate also sends every answer to a slow on-device model.

Part B, fixed code (Instant and the fallback):
- AC-013: With Instant, each of twelve question sentences (lead-in words, "whats", "tell me", "explain", "difference between", "versus", "I don't understand", a question mark only) on each rule question, the review card and the saved-rule card saves nothing, leaves the rule so far unchanged and leaves the same question or card waiting.
  - evidence: voice_rs/tests/form_questions/question_tests.rs "a_question_on_any_form_question_changes_nothing_and_the_question_waits"
  - breaker: a question is spotted by its first word only, so a lead-in word hides it.
- AC-014: On the review card and the saved-rule card "save", "seal", "pass", "cancel" and "discard" act only in a short command: "save it", "seal it", "save it and add a seal" and "add a pass please" work as today, while "I am not sure about the seal" and "I don't want to discard this" save nothing and drop nothing.
  - evidence: voice_rs/tests/form_questions/command_tests.rs "a_command_word_inside_a_sentence_saves_and_drops_nothing"
  - breaker: one word anywhere in a sentence saves or drops the rule.
- AC-015: An answer stays an answer: "how about an hour", every button label of every form question, and a two-word name that starts with a question word and has no question mark are read as today.
  - evidence: voice_rs/tests/form_questions/question_tests.rs "a_real_answer_is_never_taken_for_a_question"
  - breaker: the wider question reader swallows real answers and the form can not be finished.
- AC-016: At the name question "you pick", "you choose", "you decide", "up to you", "I don't care", "doesn't matter", "no name", "skip", "surprise me", "not sure", and "whatever" or "anything" followed only by small words ("whatever sounds good to you") give the default name.
  - evidence: voice_rs/tests/form_questions/name_tests.rs "you_choose_answers_give_the_default_name"
  - breaker: a "you choose" answer becomes the rule's name word for word.
- AC-017: At the name question a question with a question mark, or a question of four or more words, is not taken as the name; the name question waits.
  - evidence: voice_rs/tests/form_questions/name_tests.rs "a_question_at_the_name_question_is_never_the_name"
  - breaker: a rule is saved with a question as its name.
- AC-018: A question about two words ("what's a seal versus a pass", "difference between a seal and a pass") is answered with both meanings, and no spoken line in `voice_rs/dialogue/maeve.toml` uses "block" as a thing.
  - evidence: voice_rs/tests/form_questions/command_tests.rs "two_words_get_both_meanings_and_no_line_calls_a_rule_a_block"
  - breaker: only the first word is explained, or the seal card says "Seal the block on".

The closed contract's tests:
- AC-019: The protected test passes with its body unchanged: at the saved-rule card "Add Seal", "seal it", "Add Pass", "add a pass", "Undo" and "Show Rules" never start the model.
  - evidence: voice_rs/tests/harness_chat/talk_tests.rs "an_open_question_or_an_offered_button_never_starts_the_tool"
  - breaker: the new gate sends a button's own spoken words to the model.
- AC-020: The one old test that asserts the replaced three-word rule keeps its name and gets a new body: a sentence at an open rule goes to the cloud model, also at the name question and on the review card, and exact button words do not.
  - evidence: voice_rs/tests/model_drafts/open_rule_tests.rs "a_full_sentence_at_an_open_rule_goes_to_the_cloud_model_and_short_answers_do_not"
  - breaker: the old test is deleted or renamed and the replaced decision is no longer checked at all.

## Checklist coverage
- WEB-1 -> criterion:AC-010
- WEB-2 -> criterion:AC-007
- WEB-3 -> criterion:AC-008

## Derived checklist
Not used: the domain is web.

## Edge cases
- An empty message while a card waits -> AC-003
- A sentence with a cloud model that holds a button's word but is not only that word -> AC-001
- The same kind of sentence with Instant ("I am not sure about the seal") -> AC-014
- The model presses a button from an earlier card that is no longer shown -> AC-007
- The model answers the first ask and is too slow on the second -> AC-010
- The model presses the last seal confirm after the user only asked what a seal is -> AC-009
- A name that is a real question with a question mark, said by voice -> out-of-scope: it is not taken as the name by voice; typing it in the name box on the card still works.
- A model that presses a wrong button that is shown (Save Rule in place of Cancel) -> out-of-scope: fixed code can not know the user's wish; a saved rule with no seal can be turned off, and AC-009 covers what can not be undone.

## Out of scope
- Edit cards of a saved rule: they keep today's reader and are a second round.
- Instant and on-device added models do not get to read every message; they get part B only.
- No saved rule of the user is changed, renamed, turned off or deleted.
- The wait limit of a cloud ask stays 8 seconds; a shorter limit for a waiting card is decided after the new log shows real waits.
- The "Continue rule setup" button after a word is explained by fixed code stays.
- No on-screen test, no run against a real cloud model through the user's accounts, and no fix of the old failing voice checks.

## Decisions
- Only a picked cloud model hears everything | an on-device added model has a 20 second limit and reads less well, so every short answer would get slow and less sure | REVERSIBLE
- The whole-message rule replaces the three-word rule of the closed contract | a short message can be a question too, and guessing by length or by a word inside the sentence caused the bug | REVERSIBLE
- The name question goes to the cloud model | "you choose" answers and questions at the name question need a reader that understands them | REVERSIBLE
- One new tool `press`, which runs the tap code after fixed code has checked the button is shown, and one press per reply | no second copy of any button's behaviour, and a second press can not act twice | REVERSIBLE
- A model can never press the last seal confirm or the last delete confirm | a seal can not be undone and a delete loses the rule; a tap or a plain yes costs the user one word | REVERSIBLE
- Fixed code follows the same rule (part B) | Instant has no model, and fixed code is the fallback when a cloud model is slow | REVERSIBLE
- With fixed code, a message at the name question is a question only with a question mark or with four or more words | a short name may start with a question word | REVERSIBLE
- "You choose" names are read by fixed code from a list of phrases plus small words, not from whole sentences kept in the code | the list stays short and no sentence of the user is stored in the public repo | REVERSIBLE
- New tests go into two new files in `voice_rs/tests/model_drafts/` and a new folder `voice_rs/tests/form_questions/` | `open_rule_tests.rs` is at 343 lines and `tests/ladder_guard/main.rs` is at its 349 line cap | REVERSIBLE
- One old test of the closed contract gets a new body under its old name; the protected test is not touched | its three short-answer checks assert the replaced rule; the protected test already fits the new rule because "seal it" and "add a pass" are button phrases | REVERSIBLE
