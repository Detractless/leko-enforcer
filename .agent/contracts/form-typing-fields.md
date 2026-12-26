# Contract: form-typing-fields

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

Second of two contracts in the queue `model-page-polish`.

## Goal
Settings and every page under it stay open when the user clicks another app. The text rows of the add forms are real Mac text boxes with a blinking cursor and a selection, and "Add" is a small button at the right.

## Domains
Domains: ui
Verify-Timeout: 1800

## Acceptance criteria
- AC-001: A click in another app or on the desktop leaves Settings and every page under it open, on the same page, at the same scroll place, with the text typed in a form kept.
  - evidence: ui/src/native/settings_pages/page_stack.rs "a_click_in_another_app_leaves_every_page_open_where_it_was"
  - breaker: Settings shuts when the user clicks their browser.
- AC-002: The small model list still folds on a click elsewhere, and the app watches for clicks outside itself only while that list is open.
  - evidence: ui/src/native/controller.rs "a_click_elsewhere_folds_only_the_model_list_and_is_watched_only_then"
  - breaker: The drop-down list stays open over other apps, or every click on the Mac is still watched while Settings is open.
- AC-003: The X, Escape, a click on the pill, a quick hotkey tap and a click on the chat above Settings close or step back as they did.
  - evidence: ui/src/native/settings_pages/page_stack.rs "escape_the_pill_and_a_click_on_the_chat_still_close_as_before"
  - breaker: Settings can no longer be closed, or Escape skips a page.
- AC-004: The text row of an add form that has the cursor holds a real text box: the cursor blinks, a click places it, a drag selects, and select all, copy, cut, paste and undo work.
  - evidence: tests/ui/native/cards/pill-native-add-form.test.mjs "a form row is a real text box with a blinking cursor and a selection"
  - breaker: A "|" is painted after the text and nothing can be selected.
- AC-005: No form row paints a "|"; a row that does not have the cursor shows its name and its text, and a long text shows its end cut to fit.
  - evidence: ui/src/native/settings_pages/add_model/form/form_lines.rs "no_row_paints_a_bar_character"
  - breaker: The painted bar stays next to the real cursor.
- AC-006: The Key row is a password box: it shows dots, gives nothing to copy, and the key never appears in a log, in the form's debug text or in a settings file.
  - evidence: tests/ui/native/cards/pill-native-add-form.test.mjs "the key row shows dots and gives nothing to copy"
  - breaker: The key can be read on the screen or copied out of the box.
- AC-007: Tab, Shift-Tab, the Up and Down arrows and Return move between the rows and send the form as they did; Escape steps back.
  - evidence: ui/src/native/settings_pages/add_model/form/field_box.rs "tab_return_and_the_arrows_leave_the_box_for_the_next_row"
  - breaker: Return adds a line break in the box, or Tab types a tab.
- AC-008: Typed and pasted text keeps each field's limit: its longest length, one line only, and for a key only the letters a key may have.
  - evidence: ui/src/native/settings_pages/add_model/form/field_box.rs "typed_and_pasted_text_keeps_each_fields_limit"
  - breaker: A paste of a whole page fills the Name row and is sent.
- AC-009: Leaving the form by going back, closing the bar or a finished add takes the box away, wipes the key from it and gives typing back to the message bar.
  - evidence: tests/ui/native/cards/pill-native-add-form.test.mjs "leaving the form takes the box away and gives typing back"
  - breaker: A cursor blinks over another page, or the message bar takes no keys after the form.
- AC-010: On all four forms "Add" is a small pill at the right end of a bar under the rows, no wider than the "Add" on a model's page; it is grey until every row is filled and solid after.
  - evidence: ui/src/native/settings_pages/add_model/add_rows.rs "add_is_a_small_pill_at_the_right_on_every_form"
  - breaker: "Add" is still a centered row as wide as the form.
- AC-011: "Fill in every row", "Checking", the reason an add failed and a question the form asks show at the left of the same bar, cut with dots to fit, and no form is taller than it was.
  - evidence: ui/src/native/settings_pages/add_model/add_rows.rs "the_state_line_sits_left_of_add_and_no_form_is_taller"
  - breaker: The user cannot tell why "Add" did nothing, or the card grows by a row.

## Checklist coverage
- UI-1 -> criterion:AC-011
- UI-2 -> criterion:AC-007
- UI-3 -> criterion:AC-011

## Derived checklist
Not used: this contract has Domains ui.

## Edge cases
- Return with an empty row -> AC-011
- A paste with line breaks or 5000 characters -> AC-008
- The add fails halfway (no connection): the typed text stays and the cursor goes to the row to fix -> AC-007
- The user clicks another app while typing in a form -> AC-001
- The user leaves the form while it is checking -> AC-009
- Text typed in another language with an input method -> out-of-scope: a real Mac text box handles it itself; it is not tested here

## Out of scope
- A click on the chat above Settings: it still closes Settings.
- The message bar's own typing box and the Browse search box.
- The Service row (a tap still steps to the next service) and the File row (a tap still opens the file window).

## Decisions
- A click on the chat above Settings still closes it | the user named other apps only | REVERSIBLE
- The small model list still folds on a click elsewhere | it is a drop-down, not a page | REVERSIBLE
- The text rows use the same text box code as the message bar and Browse | typing should behave the same everywhere | REVERSIBLE
- The Key row uses the Mac's own password box | macOS itself shows the dots and refuses to copy | REVERSIBLE
- All four forms get the real boxes and the small "Add" | they share one code path, and two looks would confuse | REVERSIBLE
- Three criteria are shown by one new on-screen test file, run once, in the foreground, at the close of this contract | a blinking cursor and a real selection exist only in a real window | REVERSIBLE
