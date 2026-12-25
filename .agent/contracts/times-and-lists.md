# Contract: times-and-lists

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

Second of four contracts in the queue `leko-review`. Codes such as L4 match the change list from the user's review on 2026-12-25.

## Goal
Days read as names, times read the same way everywhere with a setting for it, and a rule with many websites or apps no longer makes its card taller.

## Domains
Domains: ui, data
Verify-Timeout: 1800

## Acceptance criteria

### Days and times
- AC-001: (L4) Days read "Weekdays", "Weekends", "Every day" or short names in week order such as "Mon, Wed, Fri", on the cards and in what a model is told.
  - evidence: voice_rs/tests/rule_cards/viewer_payload.rs "days_read_as_names_on_every_card"
  - breaker: A card says "days 1 2 3 4 5".
- AC-002: (L5) With the 12-hour style every time on a card, in a spoken answer and in a model's answer reads like 5:00 PM; with the 24-hour style it reads like 17:00.
  - evidence: voice_rs/tests/rule_cards/viewer_payload.rs "one_time_style_holds_for_weekly_and_one_time_rules"
  - breaker: A weekly rule says 17:00 while a one-time rule says 5:00 PM.
- AC-003: (L5) Settings has a Time style row; a click or a key press steps through "Same as my Mac", "12-hour" and "24-hour", and the next answer uses it without a restart.
  - evidence: ui/src/native/settings_pages/page_rows.rs "the_settings_page_has_a_time_style_row_that_steps_through_three_choices"
  - breaker: The row changes its word but the cards keep the old style.
- AC-004: (L5) The choice is saved whole or not at all next to the other pill settings, which stay as they were; with no saved choice, or an unknown word there, Leko uses "Same as my Mac".
  - evidence: voice_rs/src/conversation/time_style.rs "a_missing_or_unknown_time_style_is_same_as_the_mac"
  - breaker: Saving the time style wipes the picked model, or an odd word in the file stops the voice service.
- AC-005: (L5) A weekly rule keeps its exact hours when the style changes, and a model still gives times to its tools as HH:MM.
  - evidence: voice_rs/tests/added_models/turn_tests.rs "a_model_reads_the_chosen_style_and_its_tools_still_take_hh_mm"
  - breaker: 12:00 AM is saved as noon.

### Long lists
- AC-006: (L6) A card shows the first website or app and a count such as "youtube.com +20"; a rule with one target shows only its name.
  - evidence: voice_rs/tests/rule_cards/viewer_payload.rs "many_targets_read_as_the_first_and_a_count"
  - breaker: A rule for 21 websites fills the whole bar with names.
- AC-007: (L6) A click or key press on the count opens every name in a list that scrolls at a fixed height inside the card, with a way back; the card does not grow.
  - evidence: ui/src/native/inline_rules/card_shell/names_list.rs "the_count_opens_all_names_at_a_fixed_height_with_a_way_back"
  - breaker: The count can be read but the other 20 names cannot be seen anywhere.
- AC-008: (L6) The spoken delete question uses the short form, and a model still gets every name.
  - evidence: voice_rs/tests/rule_cards/viewer_payload.rs "the_delete_question_is_short_and_a_model_gets_every_name"
  - breaker: Leko reads 21 websites aloud, or a model says a website is open when it is not.

## Checklist coverage
- UI-1 -> criterion:AC-007
- UI-2 -> criterion:AC-003
- UI-3 -> criterion:AC-007
- DATA-1 -> criterion:AC-004
- DATA-2 -> criterion:AC-004
- DATA-3 -> criterion:AC-004

## Derived checklist
Not used: this contract has Domains ui and data.

## Edge cases
- Midnight and noon in the 12-hour style -> AC-005
- A rule that runs past midnight, such as 10:00 PM to 6:00 AM -> AC-002
- A rule for both websites and apps -> AC-006
- A website name longer than the row -> AC-007
- The Mac's own clock style is changed while Leko runs -> AC-004
- A rule for exactly two websites -> AC-006

## Out of scope
- Other date forms, languages and time zones.
- Changing how rules store their days and hours.
- Which words Leko understands when the user says a time.

## Decisions
- The setting starts on "Same as my Mac" | this Mac is set to the American style, so the user gets AM and PM at once | REVERSIBLE
- Model tools keep taking HH:MM | one fixed form leaves fewer mistakes for a small model | REVERSIBLE
- The local model is tested again with the new words; if its score drops by more than 2 of the 45 test messages, models keep reading 24-hour times and people still see their own style | what a model reads is not what the user sees | REVERSIBLE
- From two targets on, the card shows the first and a count | one rule that always holds is easier than a special case for two | REVERSIBLE
