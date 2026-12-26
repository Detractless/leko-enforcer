# Contract: browse-scroll-bar

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

Second of two contracts in the queue `remove-forms-browse`. The look is the one shown on the local page `remove-check-and-form-fixes.html` (changes 7 and 8). It takes the place of the contract `browse-search-scroll`: the criteria are the same, and one decision was added that says where new code goes.

## Goal
The Browse models search row looks like the rest of the app, with no outlined box, and the list of models has a scroll bar so every model found can be reached, not only the first five.

## Domains
Domains: ui
Verify-Timeout: 1800

## Acceptance criteria
- AC-001: The search row has no outlined box: a magnifier, the words and one thin line under them across the card, with the same text size as a row of an add form. The row is as high as it was, so the page is no taller.
  - evidence: ui/src/native/settings_pages/browse_models/browse_rows.rs "the_search_row_has_no_box_only_a_magnifier_words_and_a_line_under"
  - breaker: The outlined rounded box is still drawn around the search words.
- AC-002: When the list holds more than five models, a thin grey bar shows at its right edge. Its length is the share of the list that shows, its place follows the list, and it covers no row's words. With five models or fewer there is no bar.
  - evidence: ui/src/native/settings_pages/browse_models/scroll_bar/thumb_place.rs "the_bar_shows_only_for_a_long_list_and_its_length_and_place_follow_the_list"
  - breaker: Five rows show and nothing says there are more.
- AC-003: The wheel, two fingers and the Up and Down arrow keys move the list so that every model in it can be reached, up to 20 popular ones and 40 found ones, and the lit row is always in view.
  - evidence: ui/src/native/settings_pages/browse_models/browse_keys.rs "the_arrow_keys_and_the_wheel_reach_every_model_and_keep_the_lit_row_in_view"
  - breaker: The sixth model can never be seen, or the lit row moves out of sight.
- AC-004: A drag on the bar moves the list and stops at both ends. A click on a row beside the bar still opens that model.
  - evidence: ui/src/native/settings_pages/browse_models/scroll_bar/thumb_place.rs "a_drag_on_the_bar_moves_the_list_and_a_click_beside_it_opens_the_model"
  - breaker: A drag on the bar opens a model, or the list can be dragged past its last row.
- AC-005: The page keeps one height while it looks, finds nothing, is offline or shows a list, with room for five rows. A new search starts the list at its top, and a list that got shorter is never left scrolled past its end.
  - evidence: ui/src/native/settings_pages/browse_models/browse_rows.rs "the_page_keeps_its_height_and_a_new_search_starts_at_the_top"
  - breaker: The card grows with the list, or a new search shows an empty room because the old scroll place was kept.
- AC-006: In a real window, a turn of the wheel over the Browse list moves the list and the bar moves with it.
  - evidence: tests/ui/native/cards/pill-native-browse-scroll.test.mjs "the wheel moves the browse list and the bar follows"
  - breaker: The list moves in the fast tests but not on the screen.
- AC-007: In a real window, an empty row of an add form shows its own hint, never "Type a message...", and the Key box's cursor has the same color as the Model name box's cursor.
  - evidence: tests/ui/native/cards/pill-native-add-form.test.mjs "an empty row shows its own hint and the key cursor matches the others"
  - breaker: The real box still carries the message bar's hint, or the Key cursor is blue on the screen.

## Checklist coverage
- UI-1 -> criterion:AC-005
- UI-2 -> criterion:AC-003
- UI-3 -> criterion:AC-002

## Derived checklist
Not used: this contract has Domains ui.

## Edge cases
- Exactly five models in the list -> AC-002
- An empty search box: the popular list of up to 20 -> AC-003
- The search fails or the Mac goes offline while the list is scrolled down -> AC-005
- A drag that goes past the top or the bottom of the room -> AC-004
- A list that bounces past its end like a Mac window -> out-of-scope: the list stops at its ends

## Out of scope
- More than 20 popular or 40 found models: the helper's limits stay.
- A scroll bar on the Models page, the Add model page or the small model list.
- The words of the search hint: "Search, or paste a name or link" stays.

## Decisions
- New code goes in `ui/src/native/settings_pages/browse_models/scroll_bar/`, `ui/src/native/model_strip/`, `ui/src/native/controller/` and `ui/src/pill_probes/` | each change sits beside the code it changes, and some of these folder names differ from this contract's name | REVERSIBLE
- The search row no longer lights a border when it has the cursor | the blinking cursor already shows where typing goes, as in the message bar | REVERSIBLE
- The bar always shows while the list is longer than five rows; it does not fade out | its job is to say there is more | REVERSIBLE
- Only Browse gets the bar | it is the page the user named | REVERSIBLE
- The on-screen tests of both contracts run once, in the foreground, at the close of this contract | a real wheel, a real cursor color and a real hint exist only in a real window | REVERSIBLE
