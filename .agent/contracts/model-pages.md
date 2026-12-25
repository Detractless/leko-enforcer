# Contract: model-pages

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

Third of four contracts in the queue `leko-review`. Codes such as F3 match the change list from the user's review on 2026-12-25.

## Goal
Every model has a page that says what it is, who made it, how big it is and where it runs. The user finds a new model by looking through a list or searching, and does not need to know its exact name.

## Domains
Domains: ui, web, cli, data
Verify-Timeout: 1800

## Acceptance criteria

### Model page
- AC-001: (F3) The page of a model from Hugging Face shows its full name, maker, short description, date, size, license and state, with buttons to open its Hugging Face page and to show its file in Finder.
  - evidence: ui/src/native/settings_pages/one_model/info_lines.rs "a_hugging_face_model_shows_name_maker_date_size_license_and_links"
  - breaker: The page has three lines and none of them is the model's real name.
- AC-002: (F3) The page of a cloud model shows its full name, the company that runs it, whether it uses a key or a command-line tool, and where messages are sent; it never shows the key.
  - evidence: ui/src/native/settings_pages/one_model/info_lines.rs "a_cloud_model_shows_its_company_its_way_in_and_where_messages_go"
  - breaker: The user cannot tell which company gets their messages, or the key is on the screen.
- AC-003: (F3) A fact that is not known is left out; a model from a file shows its file name and folder, and Instant shows that it is part of Leko.
  - evidence: ui/src/native/settings_pages/one_model/info_lines.rs "unknown_facts_are_left_out_and_never_guessed"
  - breaker: The page shows "Maker: unknown" or a made-up maker.
- AC-004: (F5) A model that is not added yet has the same page with an Add button; an added one has Remove there.
  - evidence: ui/src/native/settings_pages/one_model/option_layers.rs "the_same_page_adds_a_new_model_and_removes_an_added_one"
  - breaker: The page before adding looks different from the page after adding, or offers Add twice.

### Finding a model
- AC-005: (F4) Browse opens with popular chat models that fit this Mac, each with its maker and about how big it is; a model shows "Tested with Leko" only when it is on Leko's own tested list.
  - evidence: daemon/tests/model_ask/search_tests.rs "the_first_list_holds_only_popular_models_that_fit_this_mac"
  - breaker: The first model in the list needs 17 GB of memory on a 16 GB Mac.
- AC-006: (F4) Typing in the search box finds models on Hugging Face after a short pause; one that is too big says "Too big" and cannot be added; the page says that search words go to Hugging Face.
  - evidence: ui/src/native/settings_pages/browse_models/search_state.rs "typing_waits_for_a_pause_and_an_old_answer_never_replaces_a_newer_one"
  - breaker: Each key press sends a request, and a slow old answer replaces the right one.
- AC-007: (F4) While it loads, finds nothing, is offline or is told to slow down, Browse says so in one plain line and offers to try again; the exact-name way of adding still works.
  - evidence: ui/src/native/settings_pages/browse_models/browse_rows.rs "loading_empty_offline_and_busy_each_have_their_own_line"
  - breaker: The page stays empty without a word when the Mac is offline.
- AC-008: (F4, F5) The size on a model's page comes from the real file that would be downloaded, and the download asks and checks as it does today; a second click on Add starts nothing new.
  - evidence: daemon/tests/model_ask/search_tests.rs "the_page_names_the_exact_file_and_a_second_add_starts_nothing"
  - breaker: The page promises 2 GB and 6 GB are downloaded, or the same model is downloaded twice at once.

### Safety and saved data
- AC-009: Names, descriptions and links from Hugging Face are treated as plain text: control characters and page code are taken out, a description is at most 300 characters, and only huggingface.co links and the known company pages can be opened.
  - evidence: daemon/tests/model_ask/search_tests.rs "text_from_the_network_is_cleaned_and_cut_before_it_is_shown"
  - breaker: A model's description opens a strange website or fills the bar with page code.
- AC-010: The new facts are saved with the model in one step; a model added before this change still loads and works, and its missing facts are looked up only when its page is opened.
  - evidence: core/src/model_catalog/added_list.rs "an_entry_without_the_new_facts_still_loads_and_keeps_its_other_fields"
  - breaker: The user's Voltron model disappears after the update.
- AC-011: The new `search` and `about` words of `leko-model-ask` print a usage line and end with a non-zero code when used wrongly, give up after 15 seconds, and write answers to stdout and errors to stderr.
  - evidence: daemon/tests/model_ask/search_tests.rs "the_new_words_print_usage_and_give_up_in_time"
  - breaker: The page waits for ever because the program never ends.

## Checklist coverage
- UI-1 -> criterion:AC-007
- UI-2 -> criterion:AC-006
- UI-3 -> criterion:AC-001
- WEB-1 -> criterion:AC-011
- WEB-2 -> criterion:AC-009
- WEB-3 -> criterion:AC-008
- CLI-1 -> criterion:AC-011
- CLI-2 -> criterion:AC-011
- CLI-3 -> criterion:AC-008
- DATA-1 -> criterion:AC-010
- DATA-2 -> criterion:AC-010
- DATA-3 -> criterion:AC-010

## Derived checklist
Not used: this contract has Domains ui, web, cli and data.

## Edge cases
- The user closes the page while a search runs -> AC-006
- A model has no description, no license or no date -> AC-003
- The file of a model was moved, so there is nothing to show in Finder -> AC-003
- A model needs a Hugging Face login or is split over several files -> AC-008
- A very long model name -> AC-001
- The search box is empty again -> AC-005
- Hugging Face changes the form of its answer -> AC-007

## Out of scope
- Stars, comments and a link to the GitHub repo.
- Browsing cloud models; they are still added by key or tool.
- Logging in to Hugging Face.
- Testing every popular model. The tested list starts empty, because neither Voltron nor Loyal passed.

## Decisions
- Browse opens with the most downloaded chat models that fit, not with "recommended" ones | no model has passed Leko's test yet | REVERSIBLE
- The first list leaves out models whose name says their safety limits were taken out, such as "uncensored" or "abliterated"; search still finds them | they take many of the top places, and Leko should not put them forward | REVERSIBLE
- Sizes in the list are worked out from the model's parameter count and say "about"; the model's page has the real size | one request for the list instead of one for each model | REVERSIBLE
- The date is called "On Hugging Face since" | it is the day the page was made, which may not be the release day | REVERSIBLE
- The maker is the maker of the original model when Hugging Face names it, and the page also says who made the file | many files are made by someone else than the maker | REVERSIBLE
- Links open with the Mac's own `open` program | no new code package is needed | REVERSIBLE
- The exact-name way of adding stays, as a pasted name or link in the same search box | the user who knows the name should not lose a way | REVERSIBLE
