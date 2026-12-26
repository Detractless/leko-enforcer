# Contract: model-page-cells

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

First of two contracts in the queue `model-pages-file-form`. The look is the one shown on the local page `model-page-and-file-form-fixes.html` (part 1).

## Goal
Every model's page shows its facts the same way: the value above a small grey label, side by side. Instant shows its state and its size on disk, and a model added from a file shows its state, its file and its folder.

## Domains
Domains: ui

## Acceptance criteria
- AC-001: Instant's page shows two cells side by side: "Ready" above "State" and its size above "Size" (for example "494 MB"). The words "Comes with" are gone from the page.
  - evidence: ui/src/native/settings_pages/one_model/option_rows_tests.rs "instant_shows_state_and_size_as_cells_and_never_comes_with"
  - breaker: Instant's page still says "Comes with Leko", or draws the label at the left and the value at the right.
- AC-002: The page of a model added from a file shows "State" and "File" as two cells in one row, and under them one cell "Folder" that is as wide as the page. It shows the saved file and folder also when the file is no longer there.
  - evidence: ui/src/native/settings_pages/one_model/side_facts.rs "a_file_model_has_state_and_file_in_one_row_and_folder_in_a_row_of_its_own"
  - breaker: "Folder" shares the row with the other two and is cut to a third of the page.
- AC-003: A file name that is too long ends in dots. A folder that is too long is cut at its start, with the dots first, so its last folders show. Nothing runs past the right edge of the page.
  - evidence: ui/src/native/settings_pages/one_model/side_facts.rs "a_long_file_name_ends_in_dots_and_a_long_folder_starts_with_dots"
  - breaker: A long folder runs out of the card, or loses its last folder.
- AC-004: The voice program measures the size of Instant's folder (the files in it and in its sub-folders, links never followed, at most 2000 files) and writes it as `bytes` in Instant's row of `modelList`. With the folder missing or empty it writes none.
  - evidence: voice_rs/src/model_choice/model_list.rs "instant_carries_the_size_of_its_folder_and_none_when_the_folder_is_missing"
  - breaker: The size is a fixed number in the code, so it is wrong after the model changes.
- AC-005: When Instant's files are not on this Mac, or the list gives no size, the page shows the one cell "State" and no "Size" cell. No cell is ever shown with an empty value or "0 MB".
  - evidence: ui/src/native/settings_pages/one_model/option_rows_tests.rs "instant_with_no_size_shows_one_state_cell_and_no_size_cell"
  - breaker: An empty "Size" cell or "0 MB" shows.
- AC-006: The pages of cloud models and of Hugging Face models, added or found in Browse, show the same facts in the same cells as before. The buttons and the width of every page do not change, and Instant still has no "Remove".
  - evidence: ui/src/native/settings_pages/one_model/option_rows_tests.rs "cloud_and_hugging_face_pages_and_every_button_are_unchanged"
  - breaker: The change moves "Messages go to", or gives Instant a "Remove" button.
- AC-007: In the light and the dark look, the cells of Instant and of a file model are drawn like the cells of the other pages: the value in the page's ink, the label small and grey, and no old list row under them.
  - evidence: ui/src/native/settings_pages/one_model/option_layers_tests.rs "instant_and_a_file_model_draw_cells_in_both_looks"
  - breaker: The cells are drawn, but the old rows are drawn under them too.

## Checklist coverage
- UI-1 -> criterion:AC-005
- UI-2 -> criterion:AC-006
- UI-3 -> criterion:AC-003

## Derived checklist
Not used: this contract has Domains ui.

## Edge cases
- Instant's folder is missing, empty or half filled -> AC-005
- Instant's folder holds a link to a big folder somewhere else -> AC-004
- A file name or a folder longer than the page -> AC-003
- The file of a file model was moved away after it was added -> AC-002
- The voice program is an older one that sends no size for Instant -> AC-005
- The size cannot be read halfway through the folder -> AC-004

## Out of scope
- A "Size" cell on the page of a model added from a file.
- The "Not added" line under a model found in Browse: unchanged.
- The Models list, the small model list and the title row of a page: unchanged.
- The add forms: the second contract.

## Decisions
- New code goes in `ui/src/native/settings_pages/one_model/cell_rows/` and `voice_rs/src/model_choice/downloads/` | the two folders beside this code each hold eight files, the most allowed | REVERSIBLE
- Instant shows "Size" in place of "Comes with Leko" | the user's choice on 2026-12-26: it reads like every other local model | REVERSIBLE
- The size is measured by the voice program each time it writes the model list, never written into the code | it is 494 MB on this Mac today and changes when the model changes | REVERSIBLE
- The measuring follows no links and stops at 2000 files; a folder it cannot read gives no size | a link could point at a huge folder, and a wrong size is worse than none | REVERSIBLE
- "Folder" has a row of its own and is cut at its start | the end of a folder path says the most | REVERSIBLE
- The install at the end of the queue replaces the voice program (`leko-voice`) as well as the app | the size comes from the voice program | REVERSIBLE
- The picture tool's Instant scene gets a made-up size | its still then shows both cells | REVERSIBLE
