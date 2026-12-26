# Contract: model-file-pick

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

Second of eight contracts in the queue `talk-and-model-pages`.

## Goal
Browse and the model page never offer a small helper file in place of the real model, and never show the size of one part for a model that is stored in many parts.

## Domains
Domains: web

## Acceptance criteria
- AC-001: When the real model file does not fit this Mac's memory or free space, the page says so with the real size; a small helper file from the same place is never offered instead.
  - evidence: daemon/src/model_ask/model_hub/hub_answer.rs "a_helper_file_never_stands_in_for_a_model_that_does_not_fit"
  - breaker: An 11 MB file is offered for a model whose real file is 6.33 GB.
- AC-002: A smaller version of the same model that does fit is still offered: Q4_K_M first, then the largest that fits.
  - evidence: daemon/src/model_ask/model_hub/hub_answer.rs "q4_k_m_wins_then_the_largest_that_fits_and_helpers_and_parts_are_skipped"
  - breaker: A model with a fitting 2 GB version is refused because its 8 GB version does not fit.
- AC-003: A model stored in parts shows "In parts" and no size, also when its own name holds "-of-" or one extra small file sits beside the parts.
  - evidence: daemon/src/model_ask/model_search/search_word.rs "a_model_in_parts_never_shows_the_size_of_one_part"
  - breaker: A model of 73 GB is listed as "about 726 MB".
- AC-004: File names and sizes from Hugging Face are checked before use: a file with no size, a size of 0, no checksum or a path in its name is never offered.
  - evidence: daemon/src/model_ask/model_hub/hub_answer.rs "each_refusal_has_its_own_code"
  - breaker: A file named with "../" in front is offered for download.
- AC-005: When free space is the cause, the answer says "no room" and carries the real file's size, so the page can name it.
  - evidence: daemon/tests/model_ask/hub_tests.rs "a_model_with_no_room_is_named_with_its_real_size_and_cannot_be_added"
  - breaker: The page says a model fits and the download then fails for lack of space.

## Checklist coverage
- WEB-1 -> out-of-scope: no new request is added; the time limits of the existing requests stay as they are
- WEB-2 -> criterion:AC-004
- WEB-3 -> out-of-scope: adding and its second-click guard are not changed

## Derived checklist
Not used: this contract has Domains web.

## Edge cases
- A place that holds only helper files -> AC-001
- A model whose name itself has "-of-" in it -> AC-003
- Hugging Face sends no file list for a model -> out-of-scope: the list then shows the "about" guess as today
- The real file fits memory but not free space -> AC-005

## Out of scope
- Downloading a model that is stored in parts.
- Any change to how the pages look; the pages already show these answers.
- Freeing space. Leko only says there is no room.

## Decisions
- A file smaller than 5% of the largest model file in the same place counts as a helper, and so does a name with "imatrix" or "mmproj" | the smallest real version of a model is far above 5% of the largest; helper files are far below | REVERSIBLE
- The first step of the build asks Hugging Face for the public file list of the two models from the user's screenshots, with a plain client name | to see which of the three found causes is the real one before fixing | REVERSIBLE
- No change in the app window | the page already shows "Too big", "In parts" and the size it is sent | REVERSIBLE
