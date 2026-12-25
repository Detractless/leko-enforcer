# Contract: rule-descriptions

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

Last of four contracts in the queue `leko-review`. Code F1 matches the change list from the user's review on 2026-12-25.

## Goal
Each rule has a short description that the user wrote, asked a model to write, or got from Leko. The rule card shows it first, and a chevron slides it to the right to show the details.

## Domains
Domains: ui, data
Verify-Timeout: 1800

## Acceptance criteria

### The card
- AC-001: The rule card shows the description of the picked rule first; Edit and Delete stay in the same place in both views.
  - evidence: ui/src/native/inline_rules/rules_viewer/viewer_layout.rs "the_description_shows_first_and_edit_and_delete_never_move"
  - breaker: The buttons jump when the user opens the details.
- AC-002: A click or key press on the chevron slides the description out to the right and shows Target, Schedule, Penalty, Seal and Pass; the chevron then brings the description back, and the card keeps its height.
  - evidence: ui/src/native/inline_rules/rules_viewer/detail_slide.rs "the_chevron_slides_the_description_right_and_back_at_one_height"
  - breaker: The card grows each time the details open, or there is no way back.
- AC-003: With the Mac's Reduce Motion setting on, the two views change without a slide.
  - evidence: ui/src/native/inline_rules/rules_viewer/detail_slide.rs "with_reduce_motion_the_views_change_at_once"
  - breaker: Someone who gets dizzy from motion sees the slide anyway.

### The words
- AC-004: A rule without its own description shows a plain one made from the rule, such as "Closes youtube.com on weekdays, 9:00 AM to 5:00 PM."; it changes when the rule changes and follows the Time style setting.
  - evidence: voice_rs/tests/rule_cards/rule_descriptions.rs "a_rule_without_a_description_gets_a_plain_one_from_the_rule"
  - breaker: A rule is blank, or its description still names the old hours after an edit.
- AC-005: The user can type or say a description on the edit card or in the chat, and saving the change keeps it word for word.
  - evidence: voice_rs/tests/rule_cards/rule_descriptions.rs "the_users_words_are_saved_as_they_are"
  - breaker: Leko rewrites or drops what the user wrote.
- AC-006: When the user asks a picked model to write one, its text shows on the edit card first and is saved only after the user says save.
  - evidence: voice_rs/tests/added_models/description_tests.rs "a_description_from_a_model_waits_for_the_users_save"
  - breaker: A model changes a rule's description that nobody asked for.
- AC-007: A description is one paragraph of at most 200 characters; a longer one is not saved and the user is told the limit.
  - evidence: voice_rs/tests/rule_cards/rule_descriptions.rs "a_description_over_200_characters_is_refused_with_the_limit"
  - breaker: A pasted page of text pushes the buttons off the card.

### Saved data
- AC-008: Descriptions are saved whole or not at all in their own file; the rules file does not change its form, and an older version of Leko still opens it and still blocks.
  - evidence: core/src/store/description_file.rs "descriptions_live_in_their_own_file_and_the_rules_file_stays_the_same"
  - breaker: After going back to an older version no rule works.
- AC-009: A missing description file is normal; a damaged one is reported in one plain line and kept as it is, and every rule still works and shows its plain description.
  - evidence: core/src/store/description_file.rs "a_damaged_description_file_is_kept_and_reported"
  - breaker: One bad character in the file wipes every description or stops the blocking.
- AC-010: A new rule never shows the description of a deleted one, and undoing a delete brings the description back.
  - evidence: voice_rs/tests/rule_cards/rule_descriptions.rs "a_new_rule_never_inherits_and_an_undone_delete_restores"
  - breaker: A new rule for games says "Keeps me off the news".

## Checklist coverage
- UI-1 -> criterion:AC-004
- UI-2 -> criterion:AC-002
- UI-3 -> criterion:AC-007
- DATA-1 -> criterion:AC-008
- DATA-2 -> criterion:AC-009
- DATA-3 -> criterion:AC-008

## Derived checklist
Not used: this contract has Domains ui and data.

## Edge cases
- The user clears the description -> AC-004
- The user picks another rule while the details are open -> AC-001
- The chevron is clicked twice quickly -> AC-002
- A description with a line break or an emoji -> AC-007
- The user cancels the edit after a model wrote a description -> AC-006
- A sealed rule: its description can be read, and changing it follows the same lock as the rule's other fields -> AC-005

## Out of scope
- The wider idea of making every change a draft.
- Descriptions for usage cards and models.
- Asking for a description while a rule is set up; it can be added at any time after.

## Decisions
- Descriptions have their own file | an older version refuses a rules file with a field it does not know, and blocking must never stop | REVERSIBLE
- The plain description is made when it is shown and is not saved | it can never be out of date | REVERSIBLE
- At most 200 characters | about four lines on the card | REVERSIBLE
- The description slides to the right and the details come in from the left, at one card height | the user asked for the slide to the right, and cards must not grow | REVERSIBLE
- Instant can save the user's own words but does not write new ones; asked to write one, it gives the plain one | Instant picks from fixed answers and cannot write | REVERSIBLE
