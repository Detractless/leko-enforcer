# Contract: site-recording-note

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

Fourth of eight contracts in the queue `talk-and-model-pages`.

## Goal
When Leko is not recording site time because its browser extension is off, the user is told so, in the answer and on the usage card. "No usage for Netflix" is never said when the truth is "nothing was recorded".

## Domains
Domains: data, ui

## Acceptance criteria
- AC-001: While a running browser has no connected Leko extension, an answer about a site's time says that site time is not being recorded in that browser and that the extension has to be turned on there.
  - evidence: voice_rs/tests/usage_answers/site_recording_tests.rs "a_site_question_says_when_site_time_is_not_recorded"
  - breaker: The user is told "no usage for Netflix today" after an evening of Netflix.
- AC-002: The look-up result that a picked model gets carries the same fact, so the model does not say the site was not used.
  - evidence: voice_rs/tests/harness_chat/answer_tests.rs "the_look_up_result_tells_the_model_that_site_time_is_not_recorded"
  - breaker: Claude reads an empty record and says "you did not open Netflix".
- AC-003: The usage card carries one note line in that case.
  - evidence: voice_rs/tests/usage_answers/site_recording_tests.rs "the_usage_card_carries_one_note_when_site_time_is_not_recorded"
  - breaker: The card shows apps only and gives no reason why the sites are missing.
- AC-004: The note is one line on the card, is never cut off, and the card does not grow by more than that one line.
  - evidence: ui/src/native/inline_rules/usage_card/usage_layout.rs "the_note_is_one_line_that_fits_and_adds_one_line_of_height"
  - breaker: The note runs out of the card or pushes the card taller every time it is shown.
- AC-005: When every running browser is connected, when no browser runs, or when the status is missing, broken or older than 10 seconds, no such claim is made and the answers are as today.
  - evidence: voice_rs/tests/usage_answers/site_recording_tests.rs "no_note_when_every_browser_is_connected_or_nothing_is_known"
  - breaker: The note stays on the card after the extension was turned back on.
- AC-006: For a past day with 10 minutes or more of browser time and no site at all, a site question is answered with "no site time was recorded that day", not with "no usage".
  - evidence: voice_rs/tests/usage_answers/site_recording_tests.rs "a_day_with_browser_time_and_no_sites_is_named_as_not_recorded"
  - breaker: Four days without any recorded site read as four days without Netflix.
- AC-007: While the browser in front has no connected extension, no site time is added to the day file; the last page seen before is not counted on.
  - evidence: cli/src/services/usage_clock/tick_recorder.rs "a_browser_without_the_extension_gets_no_site_time"
  - breaker: Hours are added to the last site seen, long after the extension was turned off.

## Checklist coverage
- DATA-1 -> out-of-scope: day files are still saved by the existing one-step write, which is not changed
- DATA-2 -> criterion:AC-005
- DATA-3 -> out-of-scope: no file changes its form
- UI-1 -> criterion:AC-004
- UI-2 -> out-of-scope: the note is text only and has no action
- UI-3 -> criterion:AC-004

## Derived checklist
Not used: this contract has Domains data and ui.

## Edge cases
- No browser is running -> AC-005
- Two browsers run, one connected and one not -> AC-001
- The status file is being written at the moment it is read -> AC-005
- The extension is turned back on -> AC-005
- A day spent only on browser pages that are not websites, such as settings pages -> AC-006

## Out of scope
- Turning the extension on. Only the user can do that in the browser.
- A new floating notice or banner in the app.
- Filling in the site time of the days that were not recorded.
- Why the extension was turned off.

## Decisions
- The note is shown in the answer and on the usage card, with no new floating notice | the user said there are too many floating things | REVERSIBLE
- The fact comes from the browser status file that the rules program already writes every few seconds | it tells a running browser without the extension apart from a browser that is not running | REVERSIBLE
- For past days the fact is worked out from the day file: browser time of 10 minutes or more and no site | the status file only knows about now | REVERSIBLE
- The note names the browser, for example "Site time is not being recorded in Vivaldi. Turn on the Leko extension there." | the user needs to know where to fix it | REVERSIBLE
- The new lines go into `voice_rs/dialogue/maeve.toml`, two sentences at most, no dashes | no spoken sentence may be written in Rust | REVERSIBLE
