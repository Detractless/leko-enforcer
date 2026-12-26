# Contract: model-show-cards

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

Seventh of eight contracts in the queue `talk-and-model-pages`. It is the "show" part of idea 2 on the user's ideas page (`leko-ideas/idea-list.html` in the scratch folder, 2026-12-25).

## Goal
Asked to see the rules, one rule or the usage, a picked model shows Leko's own card and says one short line. It no longer reads the rules out in a long message.

## Domains
Domains: data, ui

## Acceptance criteria
- AC-001: With a model picked, a show call for the rules puts the rules table in the reply, and the answer is the app's own short count line; the rules are not read out.
  - evidence: voice_rs/tests/model_shows/show_tests.rs "a_show_call_for_the_rules_opens_the_rules_table_with_the_short_line"
  - breaker: "Show me my rules" is answered with three sentences that list every rule and no card.
- AC-002: A show call for one rule by its id puts that rule's card in the reply, with one short line that names the rule.
  - evidence: voice_rs/tests/model_shows/show_tests.rs "a_show_call_for_one_rule_opens_that_rules_card"
  - breaker: "Show me the Spotify rule" opens the whole table, or the card of another rule.
- AC-003: A show call for the usage of a period puts the usage card in the reply, the same card and opening line that Instant gives for "show my usage".
  - evidence: voice_rs/tests/model_shows/show_tests.rs "a_show_call_for_usage_opens_the_usage_card_of_that_period"
  - breaker: "Show my usage this week" gets a sentence with one number and no card.
- AC-004: A show call asks the model once, saves nothing, leaves the rules file the same byte for byte, and the log row names the tool `show`.
  - evidence: voice_rs/tests/model_shows/show_tests.rs "a_show_call_is_one_ask_changes_nothing_and_is_logged"
  - breaker: Showing a card costs a second slow ask, or the log cannot tell a shown card from plain talk.
- AC-005: Cloud models and models on this Mac are both offered the show tool and told to use it when the user asks to see, show or list the rules, one rule or the usage; neither is told any longer to answer those without a tool; the number of tools is 14.
  - evidence: voice_rs/tests/model_shows/show_tests.rs "both_request_forms_offer_show_and_say_when_to_use_it"
  - breaker: Claude can show a card and the local model is still told "with no tool".
- AC-006: A message that asks to show, list, see, display, open or view the rules or the usage gets the card even when the model answers in words and sends no tool; a question about the rules that asks for no showing is still answered in the model's own words.
  - evidence: voice_rs/tests/model_shows/show_tests.rs "a_plain_ask_to_show_gets_the_card_even_when_the_model_only_talks"
  - breaker: A small model that forgets the tool still reads the rules out, or "do my rules run on weekends" opens the table and is never answered.
- AC-007: With no rule yet, a show call gives the app's offer to make the first one; with a rules file or a day file that cannot be read, the reply says so plainly and no card is shown; a rule id that is not in the list is refused like any other unknown id.
  - evidence: voice_rs/tests/model_shows/show_tests.rs "no_rules_an_unreadable_file_and_an_unknown_id_each_say_what_happened"
  - breaker: A broken rules file is shown as an empty table that reads "you have no rules".
- AC-008: A reply that holds a change and a show does the change and shows the change's own card; of two shows in one reply the first is shown.
  - evidence: voice_rs/tests/model_shows/show_tests.rs "a_change_wins_over_a_show_and_the_first_of_two_shows_is_shown"
  - breaker: A rule is changed and the card on screen is the table from before the change.

## Checklist coverage
- DATA-1 -> out-of-scope: a show call only reads; it saves nothing (AC-004 checks that)
- DATA-2 -> criterion:AC-007
- DATA-3 -> out-of-scope: the form of the rules file and the day files is not changed
- UI-1 -> criterion:AC-007
- UI-2 -> out-of-scope: no new card; the three cards keep the keyboard use they have
- UI-3 -> out-of-scope: no new card and no change to how the three cards are drawn

## Derived checklist
Not used: this contract has Domains data and ui.

## Edge cases
- The user has no rule at all -> AC-007
- The rules file is cut off halfway -> AC-007
- The model sends a rule id it made up -> AC-007
- The model sends a show together with a delete -> AC-008
- The model talks and sends no tool for "list my rules" -> AC-006
- "Do not show my rules to anyone" -> out-of-scope: it reads as an ask to show and would open the table; the reader is kept to the six words, and a wrong card changes nothing
- The browser extension is off while the usage card is shown -> out-of-scope: the note on the card is the contract `site-recording-note`, and the same card code is used here

## Out of scope
- Changes. A model's change still shows its own card; making every change wait for a yes is the next contract, `model-change-drafts`.
- A card for the meaning of a word. `explain_word` still answers in words.
- The words-only usage look-up `see_usage`. It stays for questions such as "how long was I on YouTube"; show is for "show me".
- Giving a model only some tools at a time, or letting one tool unlock another. All 14 are offered in every request.
- Instant's own answers. They already show these cards.

## Decisions
- One new tool `show` with a `what` value (rules, rule, usage), not three tools | small models pick better among fewer tools, so 13 becomes 14 and not 16 | REVERSIBLE
- With a card shown, the answer is the app's own short line and the model's words are dropped | the card says it all, a second ask would be slow, and it is what a change already does | REVERSIBLE
- The line for one rule is new in `voice_rs/dialogue/maeve.toml`, at most 2 sentences, no dashes | no spoken sentence may be written in Rust | REVERSIBLE
- The show code lives in a new folder `voice_rs/src/dialog/model_calls/`, not in `src/harness` | `src/harness` is at its 8 file limit after `usage-full-list`, and `tool_run.rs` is 4 lines under the size limit | REVERSIBLE
- New tests go in a new test folder `voice_rs/tests/model_shows/` that reuses the fake model of `tests/harness_chat/lab.rs` | `tests/harness_chat` is at its 8 file limit | REVERSIBLE
- The local model's instructions change in one line and gain one tool, with a live check on a test copy of a rules file: 5 made-up sentences that ask to see something and 5 that ask for a change or only talk, counted before and after | its wording may only change with a new check on real talks; a worse count on the 5 change sentences pauses the queue | REVERSIBLE
- The app's own reader for "asks to show" is six words (show, list, see, display, open, view) next to rules or usage | wide enough for the plain asks, narrow enough that a real question still reaches the model | REVERSIBLE
