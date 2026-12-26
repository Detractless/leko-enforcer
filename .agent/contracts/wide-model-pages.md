# Contract: wide-model-pages

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

Fifth of eight contracts in the queue `talk-and-model-pages`. The look follows the drawings the user called "really good" on 2026-12-25 (`leko-screens/wide-model-pages/` in the scratch folder), at the width chosen on the decision page.

## Goal
Browse and the page of one model open wider and grow to the left, with roomy rows and the facts side by side. Every other page, the Models list too, stays exactly as it is.

## Domains
Domains: ui, web

## Acceptance criteria

### Width
- AC-001: Browse and the page of one model are 420 points wide; every other page, the Models list too, is 348 as before.
  - evidence: ui/src/corner_column/page_width.rs "only_browse_and_the_model_page_are_wide"
  - breaker: The Models list gets wider too.
- AC-002: A wide page grows to the left: its right edge stays where the narrow page had it, and near the left edge of the screen the whole page stays on screen.
  - evidence: ui/src/corner_column/open_in_place.rs "a_wide_page_keeps_its_right_edge_and_stays_on_screen"
  - breaker: The page jumps sideways, or hangs off the screen when the pill sits in the left corner.
- AC-003: The width changes in the same glide as the height, in both directions, and ends at exactly 420 or 348.
  - evidence: ui/src/native/thread/corner_menu.rs "the_width_glides_with_the_height_and_ends_exact"
  - breaker: The page snaps wide and then slides tall, or the Models list stays 420 after going back.

### Browse
- AC-004: Each row is 46 points high and shows the name and the maker on the left, and the size and the upload date on the right, with an arrow to open it.
  - evidence: ui/src/native/settings_pages/browse_models/browse_rows.rs "a_row_shows_name_maker_size_and_upload_date"
  - breaker: The rows are as tight as today, or the date is missing.
- AC-005: The page no longer has the line about search words and Hugging Face, and it still says in one plain line when it loads, finds nothing, is offline or is told to slow down.
  - evidence: ui/src/native/settings_pages/browse_models/browse_rows.rs "loading_empty_offline_and_busy_each_have_their_own_line"
  - breaker: The removed line is still there, or the page stays empty without a word when the Mac is offline.
- AC-006: The upload date of a row comes from Hugging Face and is shown only when it reads as a real date.
  - evidence: daemon/src/model_ask/model_search/search_word.rs "a_row_carries_a_checked_upload_date"
  - breaker: A row shows "soon" or a piece of page code where the date belongs.

### Page of one model
- AC-007: The page of a model from Hugging Face shows its name, one grey line with the maker and "Local", the description, and then the facts side by side with the value above a small grey label; the date is labelled "Upload date" and no file name is shown.
  - evidence: ui/src/native/settings_pages/one_model/info_lines.rs "a_hugging_face_model_shows_side_by_side_facts_with_upload_date_and_no_file_name"
  - breaker: The page is still a table, still says "On Hugging Face since" or still shows the file name.
- AC-008: A downloaded model shows State, Size and Upload date, with the buttons Hugging Face page, Show in Finder and Remove; a cloud model shows "Cloud via CLI", State and where messages go, with Remove.
  - evidence: ui/src/native/settings_pages/one_model/info_lines.rs "a_downloaded_and_a_cloud_model_each_show_their_own_facts"
  - breaker: A cloud model shows a size, or a downloaded model offers Add again.
- AC-009: Nothing is cut off: a very long name ends with three dots, four facts fit in one row, and a fact that is not known is left out with the others spread over the row.
  - evidence: ui/src/native/settings_pages/one_model/option_layers.rs "a_long_name_and_four_facts_fit_inside_the_wide_page"
  - breaker: The license runs into the date, or a long name pushes the buttons out of the page.
- AC-010: The arrow keys, Return and Escape work on both wide pages as they did.
  - evidence: ui/src/native/settings_pages/browse_models/browse_send.rs "arrow_keys_return_and_escape_work_on_the_wide_pages"
  - breaker: The wide page can only be used with the mouse.
- AC-011: The new label "Upload date" is in the vocabulary list.
  - evidence: voice_rs/tests/model_bar_guard/list_look_rules.rs "the_upload_date_label_is_in_the_vocabulary"
  - breaker: The app shows a label that the one vocabulary does not know.

## Checklist coverage
- UI-1 -> criterion:AC-005
- UI-2 -> criterion:AC-010
- UI-3 -> criterion:AC-009
- WEB-1 -> out-of-scope: no new request; the date comes with the list request that exists
- WEB-2 -> criterion:AC-006
- WEB-3 -> out-of-scope: adding a model and its second-click guard are not changed

## Derived checklist
Not used: this contract has Domains ui and web.

## Edge cases
- The pill sits in the left corner, or the screen is small -> AC-002
- A model with no date, no license or no description -> AC-009
- A very long model name -> AC-009
- The user goes from Browse to a model and back while the page still glides -> AC-003
- Hugging Face sends a date in a new form -> AC-006

## Out of scope
- The Models list page, the Add model pages and every Settings page: no change.
- The search box itself. That is the next contract, `browse-typing-box`.
- Stars, comments and download counts.
- Wrong sizes and wrong files in the list. That is the contract `model-file-pick`.

## Decisions
- The wide pages are 420 points wide | 72 points more than the Models list reads as the same window growing; at 480 it reads as a different window | REVERSIBLE
- "Tested with Leko" stays as a fourth fact, shown only for a model that is on Leko's tested list | the drawing left it out by mistake and four facts fit in one row at 420 | REVERSIBLE
- A row shows the size as "~5.7 GB" | shorter than "about", as in the drawing | REVERSIBLE
- The date keeps its meaning, the day the model's page was made on Hugging Face, and is now called "Upload date" | the user's word for it | REVERSIBLE
- The line "What you search for is sent to Hugging Face." is removed; search words still go to Hugging Face | the user asked for the line to go | REVERSIBLE
- The window keeps one size for the widest page and the page is drawn inside it | the drawing code uses one fixed canvas width today | REVERSIBLE
- New code goes in `ui/src/corner_column/page_width.rs` | the width of a page belongs with the column's other sizes, and the first criterion already names this file | REVERSIBLE
- The on-screen suite `pill-native-model-options` is brought up to the new look and run once, in the last step of the queue | on-screen tests run only once and only with the user's yes | REVERSIBLE
