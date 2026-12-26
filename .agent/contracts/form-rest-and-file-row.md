# Contract: form-rest-and-file-row

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

Second of two contracts in the queue `model-pages-file-form`. The look is the one shown on the local page `model-page-and-file-form-fixes.html` (parts 2 and 3, with the folder mark of variant A).

## Goal
An add form opens with no cursor until the user picks a row, every empty row shows its grey hint, and "File on this Mac" is a row to type or paste a path into, with a folder mark that opens Finder.

## Domains
Domains: ui

## Acceptance criteria
- AC-001: The "Command-line tool" form and the "File on this Mac" form open with no row lit, no text box and no cursor. A click on a text row puts the cursor in that row. The first Tab, Down arrow or Return puts the cursor in the first row. The first Up arrow or Shift-Tab lights "Add". A letter typed or a paste before that changes nothing, and Escape leaves the form as before.
  - evidence: ui/src/native/settings_pages/add_model/form/typing_fields/form_state_tests.rs "a_form_that_starts_with_a_text_row_opens_with_no_cursor_until_a_click_tab_or_arrow"
  - breaker: The Name row has the cursor as soon as the form opens.
- AC-002: The "API key" form opens as before: the Service row is lit, no row has a text box, and the Down arrow goes to "Model name" and puts the cursor there.
  - evidence: ui/src/native/settings_pages/add_model/form/typing_fields/form_state_tests.rs "the_api_key_form_still_opens_on_its_service_row_with_no_box"
  - breaker: The change takes the light off the Service row, or the Down arrow skips "Model name".
- AC-003: Every empty text row shows its hint, whichever row has the cursor: Model name "as the service names it", Address "https://...", Name "shown in your list", Command "as you type it in Terminal", Hugging Face "name or link", File "path to a .gguf file". The Key row shows none, and a row with words shows none.
  - evidence: ui/src/native/settings_pages/add_model/form/form_lines.rs "every_empty_text_row_gives_its_hint_and_a_filled_row_or_the_key_row_gives_none"
  - breaker: A hint shows only in the row that has the cursor.
- AC-004: A hint is drawn in the grey of the other hints, starts where typed words would start, ends in dots before the right end of the row, and is left out of the row that has the text box, which shows its own.
  - evidence: ui/src/native/settings_pages/add_model/hint_layers.rs "an_empty_row_draws_its_hint_in_grey_after_its_name_and_never_under_a_box"
  - breaker: The hint is drawn in black like typed words, or twice in the row with the cursor.
- AC-005: The File row takes typed and pasted text like the Name row, up to 1024 letters. A pasted line break or tab counts as a space, and control marks stay out.
  - evidence: ui/src/native/settings_pages/add_model/form/form_fields.rs "the_file_row_takes_a_typed_or_pasted_path_up_to_1024_letters"
  - breaker: The File row still takes no letters and shows ".gguf file" in black.
- AC-006: The File row has a folder mark at its right end, and the text box ends before it. A click on the mark opens the Finder window. A file chosen there fills the row in place of what was typed. Closing the window with nothing chosen changes nothing.
  - evidence: ui/src/native/settings_pages/add_model/form/file_row/folder_mark.rs "a_click_on_the_folder_mark_opens_the_file_window_and_the_choice_fills_the_row"
  - breaker: A click on the mark only puts the cursor in the row, so Finder cannot be reached.
- AC-007: Return in an empty File row opens the Finder window. Return in a File row with a path adds the model. "Add" is faded and takes no click until the row has a path.
  - evidence: ui/src/native/settings_pages/add_model/form/typing_fields/form_state_tests.rs "return_in_an_empty_file_row_opens_the_file_window_and_with_a_path_it_adds"
  - breaker: The Finder window cannot be opened with the keyboard.
- AC-008: At "Add" the spaces around the path are cut, one pair of quote marks around it is taken off, and "~/" at its start becomes the home folder. A path that then does not start with "/" is refused with the line "Start the path with / or ~/" and nothing is sent.
  - evidence: ui/src/native/settings_pages/add_model/form/file_row/path_words.rs "a_typed_path_is_trimmed_unquoted_and_its_tilde_becomes_the_home_folder"
  - breaker: A path pasted with quote marks around it is refused as a missing file.
- AC-009: The path goes to the helper as one value. Quote marks, spaces and signs such as ; $ and ` in it cannot add a second field or a command, and the helper checks the file in the same way as one chosen in Finder.
  - evidence: ui/src/native/settings_pages/add_model/form/local_forms.rs "a_path_with_quotes_or_signs_goes_to_the_helper_as_one_value"
  - breaker: A quote mark in the path ends the value early and the rest is read as another field.
- AC-010: The helper gives a reason of its own for a path with nothing there and for a path that is a folder. Every other wrong file keeps the reason it had.
  - evidence: daemon/src/model_ask/model_hub/add_local.rs "a_path_with_nothing_there_and_a_folder_each_get_their_own_reason"
  - breaker: Every wrong path gets the same reason, so the form cannot say what is wrong.
- AC-011: A refused path shows one plain line at the left of "Add": "No file at that path", "That is a folder, not a model file", or as before "That file is not a model this app can use" and "Too big for the memory of this Mac". The row keeps what was typed, the cursor goes to the File row, and the next letter typed clears the line.
  - evidence: ui/src/native/settings_pages/add_model/form/typing_fields/form_state_tests.rs "a_refused_path_shows_its_plain_line_keeps_what_was_typed_and_puts_the_cursor_in_the_file_row"
  - breaker: The refusal empties the row, or the line shows a reason code.
- AC-012: While the File row has no text box, a path wider than the row is cut at its start, with the dots first, so the file name shows.
  - evidence: ui/src/native/settings_pages/add_model/form/form_lines.rs "a_long_path_is_cut_at_its_start_so_the_file_name_shows"
  - breaker: The row shows the start of the path and the file name is cut away.
- AC-013: In the real window the "Command-line tool" form opens with no text box, the Down arrow opens the box in the Name row with the cursor, and the File row of "File on this Mac" takes typed letters and shows the hint "path to a .gguf file" while it is empty.
  - evidence: tests/ui/native/cards/pill-native-add-form.test.mjs "a form that starts with a text row opens with no cursor and the file row takes a path"
  - breaker: The fast tests pass, but the real window still gives the Name box the cursor at once.

## Checklist coverage
- UI-1 -> criterion:AC-011
- UI-2 -> criterion:AC-007
- UI-3 -> criterion:AC-012

## Derived checklist
Not used: this contract has Domains ui.

## Edge cases
- An empty path, or one of only spaces -> AC-007
- A path with quote marks around it, spaces inside it, or "~/" at its start -> AC-008
- A path that does not start with "/", such as "models/a.gguf" -> AC-008
- A paste of 5000 letters, or one with line breaks -> AC-005
- The file is deleted between the typing and "Add", so the add fails halfway -> AC-011
- The Finder window is closed with nothing chosen -> AC-006
- A click on a text row while no row is lit -> AC-001
- A path to a folder, or a link that points at nothing -> AC-010
- A file dropped onto the row from Finder -> out-of-scope: dropping a file is not part of this change.
- A path written with Terminal's backslashes before its spaces -> out-of-scope: the backslashes are taken as typed, so the plain path must be pasted.

## Out of scope
- Holding the row down to open Finder (variant B on the page): the folder mark and Return do it.
- The Hugging Face way: it opens Browse as before.
- The Key box and the rows of the "API key" form: unchanged, apart from the hints of its empty rows.
- "~name/" for the home folder of another user.
- The pages of the models: the first contract.

## Decisions
- New code goes in `ui/src/native/settings_pages/add_model/`, `ui/src/native/settings_pages/add_model/form/file_row/`, `ui/src/native/settings_pages/add_model/form/typing_fields/`, `ui/src/native/controller/` and `daemon/src/model_ask/model_hub/` | each change sits beside the code it changes, and the form folder itself holds eight files, the most allowed | REVERSIBLE
- A form whose first row takes text opens with nothing lit and with no cursor | the user's words on 2026-12-26: the cursor should come only after a click, as on the "API key" form | REVERSIBLE
- A letter typed before a row is picked is dropped | the "API key" form does the same while its Service row is lit | REVERSIBLE
- Finder opens from a folder mark (variant A), and from Return in an empty File row | a hold cannot be found by looking and would slow a plain click | REVERSIBLE
- The hint of the File row reads "path to a .gguf file" | it fits the form beside the folder mark | REVERSIBLE
- A path may be 1024 letters long | the longest path macOS takes | REVERSIBLE
- The app only tidies the ends of the path; the helper alone decides whether the file is a model | one place decides, and the app's window never waits on a slow disk | REVERSIBLE
- The helper gets two new reasons, `file_gone` and `not_a_file` | the form can then say which it is; the install replaces the helper too | REVERSIBLE
- A typed path can name any file this user's account can read, the same as the Finder window | the helper takes only a plain file of a model's size with a model's first bytes, and reads nothing else from it | REVERSIBLE
- The picture tool's form scenes now show the hints | the rows draw them, so a still can show them | REVERSIBLE
- The one on-screen run covers both contracts and is done at the close of this one | one hands-off run for the whole queue | REVERSIBLE
