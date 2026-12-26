# Contract: remove-check-and-forms

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

First of two contracts in the queue `remove-forms-browse`. The look is the one shown on the local page `remove-check-and-form-fixes.html` (changes 1 to 6 and 9 to 11). It takes the place of the contract `forms-and-remove-check`: the criteria are the same, and one decision was added that says where new code goes.

## Goal
"Remove" asks "Sure?" before it removes, the add forms have their own hints, a Key row that takes every key and the same "Add" pill as a model's page, and the words for a model's kind and for the voice setting read plainly.

## Domains
Domains: ui

## Acceptance criteria
- AC-001: The first click on "Remove", or Return on it while it is lit, only turns it into "Sure?" at the same size; nothing is removed and no word is sent. The second click or Return removes the model as one click did before.
  - evidence: ui/src/native/controller/remove_check.rs "the_first_click_on_remove_only_asks_and_the_second_removes"
  - breaker: One click still removes the model.
- AC-002: "Sure?" takes no click for its first 0.4 seconds. It turns back into "Remove", with nothing removed, after 4 seconds, on Escape (the page stays open), on the back arrow, on a click anywhere else on the card, and when the page is left.
  - evidence: ui/src/native/controller/remove_check.rs "sure_ignores_a_double_click_and_goes_back_after_four_seconds_escape_or_another_click"
  - breaker: A double click removes the model, or "Sure?" stays ready to remove for good.
- AC-003: "Sure?" is filled with the page's red, with white words in the light look and black words in the dark look, each at least 4.5 to 1 against that red. A dimmed "Remove" never turns into "Sure?".
  - evidence: ui/src/native/settings_pages/one_model/option_layers_tests.rs "sure_is_solid_red_with_words_that_read_in_both_looks"
  - breaker: White words on the lighter red of the dark look are too faint to read, or only the outline is red.
- AC-004: A model on this Mac reads "Local on disk", a model added with an API key reads "Cloud via API" and a model run through a command-line tool reads "Cloud via CLI", in the top right corner of its page and after its name in the small model list. A long model name is cut with dots before it touches the corner words.
  - evidence: ui/src/native/settings_pages/one_model/info_lines.rs "the_kind_reads_local_on_disk_cloud_via_cli_or_cloud_via_api"
  - breaker: "Cloud via API key" or a bare "Local" still shows in one of the two places.
- AC-005: No row of an add form shows "Type a message...". An empty row shows its own hint: Model name "as the service names it", Address "https://...", Name "shown in your list", Command "as you type it in Terminal", Hugging Face "name or link"; the Key row shows none.
  - evidence: ui/src/native/settings_pages/add_model/form/form_lines.rs "each_form_row_has_its_own_hint_and_none_says_type_a_message"
  - breaker: The Name row still says "Type a message...".
- AC-006: The Key box sets its cursor to the same color as every other text box, in the light and the dark look.
  - evidence: ui/src/native/settings_pages/add_model/form/typing_fields/key_box.rs "the_key_box_uses_the_same_cursor_color_as_every_other_box"
  - breaker: The Key box keeps the Mac's blue cursor.
- AC-007: The Key row takes every key typed or pasted: spaces, quote marks, backslashes and letters outside plain English all enter. Only line breaks and control marks are left out, and the limit of 1000 characters stays.
  - evidence: ui/src/native/settings_pages/add_model/form/form_fields.rs "the_key_row_takes_spaces_and_every_other_printable_key"
  - breaker: A typed space vanishes without a word.
- AC-008: At "Add" the spaces and line ends around a key are cut. A key with spaces, quote marks or backslashes inside is saved and read back exactly as typed, and no such key can add a second command to the line the Keychain program reads. A key with a letter outside plain English is refused with the line "A key has only plain letters, numbers and signs".
  - evidence: daemon/src/model_ask/model_keys/key_store.rs "a_key_with_spaces_quotes_or_a_backslash_is_saved_as_typed_and_cannot_break_the_line"
  - breaker: The helper refuses a key with a space, or a quote mark ends the line early and runs what follows it.
- AC-009: When the helper refuses a key or the Keychain does not keep it, the form shows the plain reason at the left of "Add", keeps everything typed and puts the cursor in the Key row.
  - evidence: ui/src/native/settings_pages/add_model/form/form_send.rs "a_refused_key_shows_its_plain_reason_and_keeps_what_was_typed"
  - breaker: "Add" does nothing and says nothing, or the typed rows are emptied.
- AC-010: A key with spaces, quote marks or backslashes still never shows in the form's debug text, in the page snapshot, in a settings file, in a log or in a refusal line.
  - evidence: ui/src/native/settings_pages/add_model/form/typing_fields/form_state_tests.rs "a_key_with_spaces_or_quotes_stays_out_of_debug_text_and_every_line_shown"
  - breaker: The refusal line repeats the key, so it can be read on the screen.
- AC-011: With no built-in model left to download, the Add model page ends after its four ways to add: no line, no "No models to add", and the page is shorter by that much. With a built-in model still to download, the line and its rows show as before.
  - evidence: ui/src/native/settings_pages/add_model/add_rows.rs "the_add_page_ends_after_the_four_ways_when_nothing_is_left_to_download"
  - breaker: The note still shows, or an empty gap is left where it was.
- AC-012: "Add" on all four forms is drawn by the same code as "Add" on a model's page: the same height, outline, dark inside, light word and word weight. Until every row is filled it is that same pill faded to 45% and takes no click; after, it is at full strength.
  - evidence: ui/src/native/settings_pages/add_model/add_pill.rs "the_forms_add_and_the_model_pages_add_are_one_pill"
  - breaker: An empty form shows a grey word with no pill around it.
- AC-013: The first row of Settings reads "Voice" with a grey "On" or "Muted" at its right, in the style of the Time style row, and Settings has no switch. A click or Return flips it, sends the same one word as before, and keeps the page open. A voice that is already muted shows "Muted" when Settings opens.
  - evidence: ui/src/native/settings_pages/page_rows.rs "the_voice_row_reads_on_or_muted_and_a_tap_flips_it"
  - breaker: The row still shows a switch, or reads "On" while the voice is muted.

## Checklist coverage
- UI-1 -> criterion:AC-011
- UI-2 -> criterion:AC-001
- UI-3 -> criterion:AC-004

## Derived checklist
Not used: this contract has Domains ui.

## Edge cases
- A double click on "Remove" -> AC-002
- "Remove" is dimmed -> AC-003
- The page is left while "Sure?" shows, then opened again -> AC-002
- A key that is empty or only spaces -> AC-009
- A paste with line breaks or 5000 characters into the Key row -> AC-007
- The save fails halfway: the Keychain does not keep the key -> AC-009
- The voice was muted before Settings opened -> AC-013
- A key typed with an input method for another language -> AC-008

## Out of scope
- The switches on the Models page: they stay.
- A guide or readme row on the Add model page.
- The Browse search row and its scroll bar: the second contract.
- Saving a key that has letters outside plain English: it is refused with a plain line.
- The words "Cloud via CLI": not changed.

## Decisions
- New code goes in `ui/src/native/controller/`, `ui/src/native/settings_pages/add_model/`, `ui/src/native/settings_pages/add_model/form/typing_fields/`, `ui/src/native/model_strip/`, `ui/src/native/thread/`, `ui/src/pill_probes/` and `daemon/src/model_ask/model_keys/` | each change sits beside the code it changes, and these folder names differ from this contract's name | REVERSIBLE
- "Sure?" has white words in the light look and black words in the dark look | 5.8 to 1 and 7.1 to 1 against the two reds; white on the dark look's red is 2.9 to 1 | REVERSIBLE
- Escape while "Sure?" shows only takes the question back; a second Escape steps back a page | a key that cancels should not also leave | REVERSIBLE
- "Sure?" waits 0.4 seconds before it takes a click and goes back after 4 seconds | long enough to stop a double click, short enough not to stay armed | REVERSIBLE
- The helper gives the key to the Keychain program as hexadecimal codes, not inside quotes | no typed sign can end the line early, so quotes and backslashes can be saved too | REVERSIBLE
- Letters outside plain English are refused at "Add" with a plain line | the Keychain program may print such a key back in another form (a guess, not tried), so it could not be checked after saving; real keys do not have such letters | REVERSIBLE
- The one real check with a made-up key under a test name in the Keychain was done on 2026-12-26 with the user's yes: the key came back as typed and was deleted right after. No automatic test touches the real Keychain | it was the only way to know the Mac gives the key back unchanged | REVERSIBLE
- The bottom of the Add model page is left out, with no guide row | every way to add already opens its own page | REVERSIBLE
- An empty form shows "Add" faded, not hidden | it is the fade a model's page uses while it adds | REVERSIBLE
- The voice row reads "Voice" with "On" or "Muted" | "Mute voice: Yes" takes a second to read | REVERSIBLE
- The picture tool gets a scene for the add forms | their look can then be checked with no window | REVERSIBLE
- The real cursor color and the real hints are also looked at once in a real window, at the close of the second contract | one on-screen run for both parts | REVERSIBLE
