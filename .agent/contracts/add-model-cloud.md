# Contract: add-model-cloud

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
First of two contracts in the queue `add-model`. It follows the plan `add-model-plan-2026-12-24.md`.

## Goal
On the "Add model" page the user can add a cloud model with an API key, or a command-line tool of their own. The added model shows up in the Models page and in the bar, can be picked, and talks through the same guarded harness as Claude, Codex and Gemini.

## Domains
Domains: data, ui, cli
Verify-Timeout: 1800

## Acceptance criteria

### The page
- AC-001: The Add model page always shows the rows "API key" and "Command-line tool", also when no model is waiting to be downloaded or brought back; removed models are still listed below them.
  - evidence: ui/src/native/settings_pages/add_model/add_rows.rs "the_add_model_page_always_offers_the_ways_to_add"
  - breaker: With an empty download list the page still says "No models to add" and there is no way to add anything.
- AC-002: A form can be filled in and sent with the keyboard alone: Tab and Shift-Tab move between the fields, Return sends, Esc goes back one page and drops what was typed; a form with an empty needed field is not sent and names that field.
  - evidence: ui/src/native/settings_pages/add_model/form/form_state.rs "a_form_is_filled_sent_and_left_by_keyboard_alone"
  - breaker: Esc closes the bar with the key still held in the form, or Return sends a form with no model name.
- AC-003: The form shows its three states: fields to fill in, "Checking" while the app looks, and one plain line for each reason the add failed; every such line and the longest allowed name fit the bar.
  - evidence: ui/src/native/settings_pages/add_model/form/form_state.rs "every_form_state_and_error_line_fits_the_bar"
  - breaker: A refused key leaves the form as it was with no word about why.
- AC-004: The key field shows dots, never the letters, and the key is in no text the bar draws, prints or sends to the voice service.
  - evidence: ui/src/native/settings_pages/add_model/form/form_state.rs "the_key_is_never_drawn_printed_or_posted"
  - breaker: The key is posted as a bar word and ends up in the decision log.

### The key
- AC-005: The key reaches the helper program on its input only and is saved in the Mac's Keychain; it is not in any program argument, environment value, output line, error line or file the app writes.
  - evidence: daemon/tests/model_ask/key_tests.rs "the_key_is_only_ever_on_the_input_and_in_the_key_store"
  - breaker: The key can be read with a process list, or sits in `added-models.json`.
- AC-006: A key is only sent to the https address of its own service: a redirect to another address is not followed, and an "Other" address that is not https is refused before anything is sent.
  - evidence: daemon/tests/model_ask/key_tests.rs "a_key_goes_to_its_own_service_and_never_follows_a_redirect"
  - breaker: A service answer with a redirect hands the key to a stranger.
- AC-007: Before a model is added the service's own model list is read with the key: a refused key, an unknown model name and no connection each give their own reason, an unknown name offers up to 3 close names, and nothing is saved in any of these cases.
  - evidence: daemon/tests/model_ask/add_tests.rs "a_bad_key_a_wrong_name_and_no_connection_add_nothing"
  - breaker: A typing mistake in the model name is only noticed later, when every message falls back to Instant.

### The talk
- AC-008: A message to a model added by key is answered through the harness for each request shape (OpenAI style and Anthropic style), and the answer text is read out of each.
  - evidence: daemon/tests/model_ask/chat_tests.rs "each_service_shape_is_asked_and_read"
  - breaker: The model answers and the app reports "did not answer" on every turn.
- AC-009: An added command-line tool gets the prompt on its input and its plain output is the answer; its arguments are passed as separate words with no shell, and a command that does not exist or may not be run is refused when it is added.
  - evidence: daemon/tests/model_ask/chat_tests.rs "a_custom_tool_gets_the_prompt_and_no_shell_reads_its_words"
  - breaker: A semicolon in the arguments starts a second command.
- AC-010: A picked added model answers a turn, asks for tools and is refused on a sealed rule exactly as a built-in cloud model is.
  - evidence: voice_rs/tests/added_models/turn_tests.rs "an_added_model_talks_and_a_sealed_rule_stays_sealed"
  - breaker: The added model takes a second path that skips the rule check.
- AC-011: A slow, failed or refused added model hands the turn to Instant with the one line that names the added model by its own name; a new turn or Esc stops the helper and everything it started.
  - evidence: voice_rs/tests/added_models/turn_tests.rs "a_failed_added_model_is_named_and_instant_answers"
  - breaker: The line says "Codex did not answer" for a model the user added.

### The lists
- AC-012: An added model has a row on the Models page and in the bar with the group hint "Cloud via API key" or "Cloud via CLI", below the built-in tools; its Info page says "Your message and your rules are sent to" and its name.
  - evidence: ui/src/native/model_strip/local_pick/bar_rows.rs "added_cloud_models_are_listed_below_the_tools_with_their_kind"
  - breaker: A cloud model is shown as "Local", so the user thinks their rules stay on the Mac.
- AC-013: Removing an added model takes it off every list and deletes its key from the Keychain; when it was the picked one, the choice goes to the next ready model. The user's own command-line program is never touched.
  - evidence: voice_rs/tests/added_models/list_tests.rs "removing_an_added_model_clears_its_key_and_its_choice"
  - breaker: The key stays in the Keychain after the model is gone.
- AC-014: A settings file and a list from before this feature load as they did: the same models, the same choice, no added rows.
  - evidence: voice_rs/tests/added_models/list_tests.rs "older_files_load_unchanged"
  - breaker: After the update the picked model is reset.
- AC-015: The added list is saved by a side file and a rename; an empty or broken list is reported in one line, left as it is, and the built-in models keep working.
  - evidence: core/src/model_catalog/added_list.rs "a_broken_added_list_is_reported_and_left_alone"
  - breaker: One bad character in the list removes every added model for good.

### The helper program
- AC-016: `leko-model-ask` with wrong or missing words prints a usage line on the error output and ends with a non-zero code; results go to the normal output; adding the same model twice keeps one entry and says so.
  - evidence: daemon/tests/model_ask/add_tests.rs "wrong_words_print_usage_and_a_second_add_keeps_one_entry"
  - breaker: Two rows with the same name appear and removing one removes both.
- AC-017: The bar and the voice service hold no key and call no web address for models themselves, `Cargo.lock`, `ui/Cargo.toml` and `voice_rs/Cargo.toml` stay the same, every new file has at most 349 lines and no new folder holds more than 8 code files.
  - evidence: voice_rs/tests/added_models/source_scan.rs "only_the_helper_program_touches_a_key_or_a_service"
  - breaker: A later edit reads the key inside the voice service, where turns are logged.

## Checklist coverage
- DATA-1 -> criterion:AC-015
- DATA-2 -> criterion:AC-015
- DATA-3 -> criterion:AC-014
- UI-1 -> criterion:AC-003
- UI-2 -> criterion:AC-002
- UI-3 -> criterion:AC-003
- CLI-1 -> criterion:AC-016
- CLI-2 -> criterion:AC-016
- CLI-3 -> criterion:AC-016

## Derived checklist
Not used: this contract has Domains data, ui and cli.

## Edge cases
- A key pasted with a space or a line end around it -> AC-007
- No internet while adding -> AC-007
- The service answers with a redirect -> AC-006
- The Keychain is locked or says no -> AC-005
- A tool path with a space in it -> AC-009
- The tool prints nothing -> AC-011
- The picked added model is removed -> AC-013
- The added list is broken -> AC-015
- An added name equal to a built-in one, such as "Claude" -> AC-016
- The user's account has no credit left -> AC-011
- The key is withdrawn at the service after it was added -> AC-011

## Out of scope
- Hugging Face names and files on this Mac (second contract of the queue).
- A spending limit or a count of what the service charges.
- Signing in with an account in place of a key.
- Services on this Mac or on plain http addresses.
- Changing a saved key: remove the model and add it again.
- Adding models by voice or through the `leko` command.
- Showing the answer word by word; any change to the harness tools or the rule check.

## Decisions
- One small helper program, `leko-model-ask`, does all web calls, key handling and tool starts; the voice service calls it the way it calls Claude today | one guarded path, and the key never enters the service that writes logs | REVERSIBLE
- The program lives in `daemon/src/model_ask/` | that crate already has the web library, so no new library is needed | REVERSIBLE
- The key goes in the Keychain through Apple's own `security` program, with the key on its input | a rebuilt app should not make macOS ask again (a guess, checked in the first build step) | REVERSIBLE
- If that check fails, the key goes in a file only the user's account can read, and the final report says so | the build does not stop for a question | REVERSIBLE
- Services offered: OpenAI, Anthropic, Google Gemini, OpenRouter and "Other" (any https address in the OpenAI style) | two request shapes cover all of them | REVERSIBLE
- The user types the model name and it is checked against the service's list | a built-in list of names would be out of date in weeks | REVERSIBLE
- The key check reads the model list and sends no message | it costs nothing on the user's account | REVERSIBLE
- The group hint is "Cloud via API key" | matches "Local" and "Cloud via CLI" | REVERSIBLE
- The time limit stays 8 seconds for each ask | the same as the built-in tools | REVERSIBLE
- The added models are kept in a new file `added-models.json` next to `pill-config.json` | the settings file and its format stay as they are | REVERSIBLE
