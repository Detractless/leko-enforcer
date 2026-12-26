# Contract: model-page-trim

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

First of two contracts in the queue `model-page-polish`.

## Goal
One model's page shows its kind ("Cloud via CLI", "Cloud via API key" or "Local") in the top right corner, a downloaded local model shows only its State and its Size, and one button takes the place of "Hugging Face page" and "Show in Finder".

## Domains
Domains: ui

## Acceptance criteria
- AC-001: On every model's page the kind is drawn in grey at the right end of the title row, and no line with the kind stays under the title.
  - evidence: ui/src/native/settings_pages/one_model/option_layers.rs "the_kind_is_drawn_at_the_right_end_of_the_title_row_and_not_under_it"
  - breaker: The kind is still on its own line under the title, or it shows in both places.
- AC-002: A long name is cut with dots before it reaches the kind; the two never overlap at the page's width.
  - evidence: ui/src/native/settings_pages/one_model/option_rows.rs "a_long_name_is_cut_before_it_reaches_the_kind"
  - breaker: A long model name runs under "Cloud via API key".
- AC-003: The page of an added Hugging Face model shows State and Size and no other fact: no creator, no upload date, no license, no "Tested with Leko".
  - evidence: ui/src/native/settings_pages/one_model/info_lines.rs "an_added_local_model_shows_only_its_state_and_its_size"
  - breaker: The creator's name or the upload date still shows after the download.
- AC-004: A model found in Browse and not added yet keeps its creator, upload date and license.
  - evidence: ui/src/native/settings_pages/one_model/info_lines.rs "a_model_not_added_yet_keeps_its_creator_date_and_license"
  - breaker: The facts that help the user choose are gone from the page where they choose.
- AC-005: An added model's page has one button, "Show in Finder", where it had two. One tap shows the file in Finder and, for a Hugging Face model, copies its Hugging Face link.
  - evidence: ui/src/native/settings_pages/one_model/link_open.rs "one_tap_shows_the_file_and_copies_the_hugging_face_link"
  - breaker: Both old buttons are still there, or the tap does only one of the two things.
- AC-006: The button fits what the model has: a file on this Mac only shows the file and copies nothing; a Hugging Face model whose file is not on the Mac reads "Copy link" and only copies; a cloud model and Instant have no such button.
  - evidence: ui/src/native/settings_pages/one_model/option_rows.rs "the_one_button_fits_what_the_model_has"
  - breaker: "Show in Finder" is offered for a file that is not there, or a link is copied for a model that has none.
- AC-007: After a tap that copied the link the button reads "Link copied" at once, with the pointer still on it, and reads its own words again 1.5 seconds later without any move of the pointer.
  - evidence: ui/src/native/settings_pages/one_model/option_layers.rs "the_button_says_link_copied_at_once_and_its_own_words_again_after_a_moment"
  - breaker: The clipboard is replaced with no sign, or the new words show only after the pointer leaves the button.
- AC-008: The copied link is built from the checked model name and is an https address on huggingface.co; the tests never touch the real clipboard.
  - evidence: ui/src/native/settings_pages/one_model/link_open.rs "only_a_checked_hugging_face_link_is_copied"
  - breaker: Text that came from the network lands on the clipboard.
- AC-009: The button is reached and used with the keyboard alone: the arrow keys light it and Return does what a tap does.
  - evidence: ui/src/native/settings_pages/one_model/option_rows.rs "return_on_the_lit_button_does_what_a_tap_does"
  - breaker: The one button works only with the mouse.
- AC-010: No model's page is taller than it was before this change.
  - evidence: ui/src/native/settings_pages/one_model/option_layers.rs "no_model_page_is_taller_than_before"
  - breaker: Moving the kind adds a row and the card grows.

## Checklist coverage
- UI-1 -> criterion:AC-006
- UI-2 -> criterion:AC-009
- UI-3 -> criterion:AC-002

## Derived checklist
Not used: this contract has Domains ui.

## Edge cases
- A model with no known size -> AC-003
- A model name that is not a plain "owner/name" -> AC-008
- The file is deleted while the page is open, so Finder has nothing to show -> AC-006
- A name so long that it fills the title row -> AC-002
- The model is removed while its page is open -> out-of-scope: the page already steps back to Models; that is not changed here

## Out of scope
- The page of a model that is not added yet: it keeps its facts and its "Hugging Face page" button, since it has no file to show.
- The "File" and "Folder" rows of a model added from a file on this Mac.
- The rows of the Models list and of Browse.

## Decisions
- One button named "Show in Finder" that also copies the Hugging Face link, with "Link copied" shown for 1.5 seconds | it is the user's idea, and the sign keeps the copy from being silent | REVERSIBLE
- The license and "Tested with Leko" also go from an added model's page | the user asked for State and Size only | REVERSIBLE
- A model that is not added yet keeps its creator, upload date, license and "Hugging Face page" button | they help the user choose, and the user spoke of a model that is downloaded | REVERSIBLE
- Instant and a file on this Mac say "Local" in the corner and lose their "Type" row | the kind has one place on every page | REVERSIBLE
