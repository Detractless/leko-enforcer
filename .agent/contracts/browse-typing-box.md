# Contract: browse-typing-box

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

Sixth of eight contracts in the queue `talk-and-model-pages`.

## Goal
The search box on Browse is a real Mac text box: it has a blinking cursor, shows when it has focus, and lets the user select, copy and paste as anywhere else on the Mac.

## Domains
Domains: ui
Verify-Timeout: 1800

## Acceptance criteria
- AC-001: Opening Browse puts a real text box into the search field with a blinking cursor; typing, the arrow keys, select all, copy, cut and paste work in it.
  - evidence: tests/ui/native/cards/pill-native-browse-search.test.mjs "the search box is a real text box with a blinking cursor"
  - breaker: The box only paints a "|" at the end of the text and no cursor ever blinks.
- AC-002: The field is 36 points high with a border and a magnifier; the border is lit while the box has the cursor; an empty box shows its hint; no "|" is painted.
  - evidence: ui/src/native/settings_pages/browse_models/browse_rows.rs "the_field_paints_no_bar_character_and_lights_when_it_has_the_cursor"
  - breaker: The user cannot tell whether typing will go into the box.
- AC-003: Typing still waits for a short pause before it searches, and an old answer never replaces a newer one.
  - evidence: ui/src/native/settings_pages/browse_models/search_state.rs "typing_waits_for_a_pause_and_an_old_answer_never_replaces_a_newer_one"
  - breaker: Every key press sends a request.
- AC-004: From the box, Return, Escape and the down arrow do what they did: open or add, go back, and move into the list.
  - evidence: ui/src/native/settings_pages/browse_models/browse_send.rs "return_escape_and_the_down_arrow_from_the_box_do_what_they_did"
  - breaker: Return adds a line break in the box and nothing opens.
- AC-005: Leaving Browse, by going back, closing the bar or opening a model, takes the box away and gives typing back to the message bar; no cursor is left behind.
  - evidence: tests/ui/native/cards/pill-native-browse-search.test.mjs "leaving browse gives typing back to the message bar"
  - breaker: After Browse the message bar takes no keys, or a cursor blinks over another page.
- AC-006: A pasted name or link still adds a model by its exact name, and a paste is cut to one line of at most 200 characters.
  - evidence: ui/src/native/settings_pages/browse_models/browse_send.rs "a_pasted_name_or_link_still_adds_by_exact_name"
  - breaker: Pasting a whole page of text fills the box and sends it all as a search.
- AC-007: The box sits inside the field at the wide page's width, and text longer than the box scrolls in one line.
  - evidence: ui/src/native/settings_pages/browse_models/search_box.rs "the_box_sits_inside_the_field_and_long_text_stays_on_one_line"
  - breaker: Long text wraps under the field and covers the first row.

## Checklist coverage
- UI-1 -> criterion:AC-002
- UI-2 -> criterion:AC-004
- UI-3 -> criterion:AC-007

## Derived checklist
Not used: this contract has Domains ui.

## Edge cases
- The user leaves Browse while a search runs -> AC-005
- A paste with line breaks or 5000 characters -> AC-006
- The box is emptied again -> AC-002
- The user clicks a row while the cursor is in the box -> AC-004
- Text typed in another language with an input method -> out-of-scope: a real Mac text box handles it itself; it is not tested here

## Out of scope
- The Add model pages. Their fields are still painted and keep the "|" for now.
- The message bar's own typing box.
- The older fault where the bar keeps taking keys after a sent answer.

## Decisions
- The box uses the same text box code as the message bar where it can, not a second copy | typing should behave the same everywhere | REVERSIBLE
- Focus is shown by a lit border, not by the Mac's blue ring | it fits the dark look of the bar | REVERSIBLE
- Two criteria are shown by one new on-screen test file, run once, in the foreground, at the close of this contract | a blinking cursor and real focus exist only in a real window | REVERSIBLE
- The Add model pages are left for a later change | their folder is at its size limits, so they need their own small plan | REVERSIBLE
