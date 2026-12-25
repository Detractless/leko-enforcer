# Contract: card-fixes

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

First of four contracts in the queue `leko-review`. Codes such as B1 match the change list from the user's review on 2026-12-25.

## Goal
The resting pill is easy to read, and the cards in the chat behave: no stuck search box, no late scroll, no button shown twice, no broken open row, and the top of a tall card stays in view.

## Domains
Domains: ui
Verify-Timeout: 1800

## Acceptance criteria

### Bugs
- AC-001: (B1) The app and website list stops when the fingers stop; the Mac's own glide is off for it, as it is for the chat.
  - evidence: ui/src/native/inline_rules/card_shell/inner_scroll.rs "the_list_moves_with_the_macs_own_glide_off"
  - breaker: After a fast scroll the list speeds up once more by itself.
- AC-002: (B2) A click outside the search box and its list ends the search; typing then goes to the message bar with the earlier text back in it, and every ticked app and website stays ticked.
  - evidence: ui/src/native/inline_rules/app_hooks.rs "a_click_outside_ends_the_search_and_keeps_the_ticks"
  - breaker: The user clicks the message bar and types, and the words land in the search box.
- AC-003: (B3) The dotted line and the spot that shows its hint sit under their own words, also when the words are at the right end of a row.
  - evidence: ui/src/native/term_hints/underlines.rs "a_line_for_right_side_words_starts_under_the_words"
  - breaker: The line is drawn left of "Force Close Penalty".
- AC-004: (B4) An opened row on the edit card shows only its choices, with the current one filled in; picking one closes the row and shows the new value.
  - evidence: ui/src/native/inline_rules/edit_cards/edit_layout.rs "an_open_row_shows_each_choice_once_and_a_pick_closes_it"
  - breaker: The row shows three penalties at once, one of them twice.
- AC-005: (B5) "Yes, delete it." and close forms of it count as yes to the open question, and "Yes, delete the other one" does not.
  - evidence: voice_rs/src/dialog/block_step.rs "yes_with_a_safe_tail_counts_and_yes_with_another_thing_does_not"
  - breaker: Leko asks again after a clear yes, or deletes a rule the user did not mean.

### Look
- AC-006: (L1) The resting pill is 90 by 36 points with round ends and the word Leko at 18 points.
  - evidence: ui/src/native/rest_pill/pill_draw.rs "the_pill_is_ninety_by_thirty_six_with_round_ends_and_the_word_leko"
  - breaker: Only the frame grows and the word stays small.
- AC-007: (L1) A spot saved for the smaller pill still puts the whole bigger pill on the screen.
  - evidence: ui/src/native/rest_pill/saved_spot.rs "a_spot_saved_at_the_edge_keeps_the_bigger_pill_on_the_screen"
  - breaker: After the update a part of the pill is past the edge of the screen.
- AC-008: (L2) When an answer row has more than fits, the answer comes first and both arrows sit side by side at the right end.
  - evidence: ui/src/native/footer/app_discovery/chevron_row.rs "both_arrows_sit_together_at_the_right_end"
  - breaker: One arrow is at each end of the row.
- AC-009: (L3) A bottom button shows only when the open card does not have it: "Add Seal" and "Add Pass" stay on the ready-to-save card, and the edit, delete and usage cards have none; saying or typing the answer still works.
  - evidence: ui/src/native/footer/mode.rs "a_bottom_button_that_the_card_already_has_is_not_shown"
  - breaker: "Save Rule" shows twice, or a click on "Add Pass" presses "Add Seal" because a hidden button is still counted.
- AC-010: (L7) The delete card has two buttons, Cancel and a red Delete, and names the rule in the card and not on a button.
  - evidence: ui/src/native/inline_rules/edit_cards/delete_card.rs "the_delete_card_has_cancel_and_a_red_delete"
  - breaker: The button says "Delete News" and has the same color as Save.
- AC-011: (L8, S1, S2, S3) The file row reads ".gguf file", both search texts end in three dots, the title "Command-line tool" is shown whole, and Add is drawn as a button.
  - evidence: ui/src/native/settings_pages/model_layers.rs "the_add_page_has_a_whole_title_and_a_real_add_button"
  - breaker: The title is cut off and Add looks like plain text.
- AC-012: (F2) A new card that fits is shown whole; one that is taller than the view stops with its top in view and can be scrolled; plain text answers follow the newest line as before.
  - evidence: ui/src/native/thread/glide_scroll.rs "a_card_taller_than_the_view_stops_at_its_top"
  - breaker: The 7-day usage card hides its title and total above the edge.

## Checklist coverage
- UI-1 -> out-of-scope: no screen is added; the empty and error states of these cards stay as they are
- UI-2 -> criterion:AC-009
- UI-3 -> criterion:AC-011

## Derived checklist
Not used: this contract has Domain ui.

## Edge cases
- The user ticks apps, clicks away and opens the search again -> AC-002
- A row whose current value is not one of the choices -> AC-004
- "Yes, but keep it" while the delete question is open -> AC-005
- The pill was saved in a corner of a screen that is no longer connected -> AC-007
- A card grows while the user has scrolled up by hand -> AC-012
- The answer row has only one page -> AC-008

## Out of scope
- Moving messages from Instant to the picked model while a question is open.
- A pill size setting; the size is fixed.
- The clean-up of the bar's code that was talked about before.

## Decisions
- Pill 90 by 36 with an 18 point word (size C) | the user agreed to it | REVERSIBLE
- A tall card stops at its top, not at its end | the title and the total are what the user asked for | REVERSIBLE
- Bottom buttons are hidden where they are drawn, and the list of answers stays whole | spoken and typed answers read that list | REVERSIBLE
- Delete is red, as Remove is on the model page | a delete should not look like Save | REVERSIBLE
