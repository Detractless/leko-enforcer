# Contract: local-cloud-look

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. This contract is piece 1 of 4 in the queue `model-list-look`; the queue is opened with `/contract queue open model-list-look`.

## Goal
In the list under the model name, a model that runs on this Mac says "Local" and a tool that is set up says "Cloud via CLI", with one thin line between the two groups. The spoken line and the vocabulary use the same words.

## Domains
Domains: ui
Verify-Timeout: 1800

## Acceptance criteria

### The words
- AC-001: In the list under the model name, the hint of Instant is "Local", the hint of a tool that is set up is "Cloud via CLI", and the hint of a tool that is not set up stays "not set up" on a dimmed row; no hint says "on this Mac" and no hint names the tool.
  - evidence: ui/src/native/model_strip/strip_lists.rs "the_model_list_holds_only_the_other_models_in_a_fixed_order_with_their_hints"
  - breaker: One row keeps the old words, so the list mixes "on this Mac" with "Cloud via CLI".
- AC-002: A model the user added shows the hint "Local" beside its name and its cube icon.
  - evidence: ui/src/native/model_strip/strip_shown_tests.rs "the_bar_list_is_built_from_the_model_list_and_offers_added_models_by_name"
  - breaker: Added models are built on a second code path that still writes "on this Mac".
- AC-003: When the settings file changes while the app runs, the open list shows the new hint words with no restart.
  - evidence: ui/src/daily_driver/settings_refresh.rs "a_chosen_model_change_is_picked_up_without_a_restart"
  - breaker: The refresh test still pins the three old hints, or the refresh path builds its rows from an older copy of the words.
- AC-004: When a turn needs a local model and none is ready, the one spoken line is "That needs a local model. Open Models to get one."
  - evidence: voice_rs/tests/model_list/main.rs "a_turn_that_needs_an_on_device_model_gets_one_plain_reply_when_none_is_ready"
  - breaker: The list says "Local" while the app still says "a model on this Mac", so the same thing has two names.

### The line between the groups
- AC-005: One 1 point line sits between the last local row and the first cloud row, and only when the list holds at least one row of each kind; a list of one kind has no line, and there is never more than one line.
  - evidence: ui/src/native/model_strip/local_pick/bar_rows.rs "one_line_sits_between_the_local_rows_and_the_cloud_rows_only_when_both_show"
  - breaker: With Instant in use and nothing added, a line is drawn above the first tool with nothing over it.
- AC-006: The line takes a 9 point band; the height of the list, every row's click area, the lit row and the scroll limit all count that band, the last row is not cut off, and the line itself never lights up and takes no click.
  - evidence: ui/src/native/model_strip/strip_sizes.rs "the_list_height_and_every_click_area_count_the_group_line"
  - breaker: The rows are drawn 9 points lower but the click areas are not moved, so a click on Gemini picks Codex.
- AC-007: With more than 8 rows the list stays 8 rows and the line tall and scrolls inside the bar, and the line moves with the rows; a list of only tools looks as it did before this piece apart from the hint words.
  - evidence: ui/src/native/model_strip/strip_shown_tests.rs "the_bar_list_scrolls_past_eight_rows_and_four_built_in_models_look_as_before"
  - breaker: The scroll limit forgets the 9 points, so the last row of a long list cannot be reached.
- AC-008: In the dark and the light theme the line is the same neutral gray as the lines on the Settings page, and this piece adds no colour to the list.
  - evidence: ui/src/pill_probes/page_scenes.rs "the_bar_list_with_an_added_model_is_gray_in_dark_and_light"
  - breaker: The line or a hint is drawn in a tint, so the bar gains a colour nobody approved.

### Record and guardrails
- AC-009: The vocabulary names the new hints: the hint list of the model strip reads "Local", "Cloud via CLI" and "not set up", the model line of `docs/vocab/USER_VOCABULARY.md` says the same, and the banned-words test passes.
  - evidence: docs/vocab/leko-ladder.json:113
  - breaker: The vocabulary still lists "on this Mac" and "sends your message to Claude", so the next piece copies the old words.
- AC-010: Every test name that the finished contracts cite as evidence still exists in the file they cite.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "every_test_named_by_the_finished_bar_contracts_still_exists"
  - breaker: A test is renamed to match the new words and an approved contract now points at nothing.
- AC-011: Every code file this piece adds or changes has at most 349 lines, no folder it touches holds more than 8 code files, no em dash or en dash appears in them, no file is deleted, `Cargo.lock` gains no package, and nothing under the protected paths is changed.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "the_local_cloud_look_keeps_every_size_folder_dash_and_protected_path_rule"
  - breaker: `strip_lists.rs` (323 lines) or `strip_layers.rs` (313 lines) grows past the limit.

## Checklist coverage
- UI-1 -> out-of-scope: this piece adds no screen and loads nothing; the list keeps the states it has
- UI-2 -> out-of-scope: the line adds no action, and the way a model is picked from the list is unchanged
- UI-3 -> criterion:AC-006

## Derived checklist
Not used: this contract has Domain ui.

## Edge cases
- Instant is in use and nothing is added, so the list holds only tools -> AC-005
- A cloud model is in use and three added models are listed -> AC-005
- Nine rows and the line -> AC-007
- The pointer rests on the line -> AC-006
- A tool is not set up -> AC-001
- No model is ready when a waiting question is answered -> AC-004
- An added model has a very long name -> out-of-scope: the name already ends in dots and that is unchanged here

## Out of scope
- New colours, a tint or a badge for either group.
- The hint "Cloud via API". It comes with the build that adds API keys.
- Headings over the groups.
- The Models page, which already has its own line between the groups.
- Any change to which models are offered, their order or what a tap does.
- Running the on-screen suites under `tests/ui/native/`. They run once at the end of the queue, only with the user's yes.
- Joining the work into the main version and installing it over the live app. Each needs its own yes.

## Decisions
- The hints change from "on this Mac" and "sends your message to Claude" to "Local" and "Cloud via CLI" | the user's words of 2026-12-24; this replaces the hint words of the finished `model-strip` contract (its AC-006 and its hint decision) | REVERSIBLE
- The plain sentence that the message is sent to the tool moves to "Get info" in piece 4 | the short hint no longer says it, and the user should still be able to read it | REVERSIBLE
- "Local" says where the model runs and nothing more | when Instant is unsure a helper step asks Claude by default (`docs/spec/teacher_policy.toml:23`), so no text may claim that nothing leaves the Mac | REVERSIBLE
- The spoken line changes to "That needs a local model. Open Models to get one." | one name for one thing; this replaces the words of the finished `models-page` contract (its AC-025) | REVERSIBLE
- The line is 1 point in a 9 point band, the same as on the Settings and Models pages | one look for a line everywhere in the bar | REVERSIBLE
- The line is part of the one row list that decides heights and click areas | a line drawn outside that list is how click areas drift | REVERSIBLE
- Tests named by finished contracts keep their names and stay in their files; their bodies check the new words | locked contracts point to them | REVERSIBLE
- The new guard test goes in a new file `voice_rs/tests/model_bar_guard/list_look_rules.rs` | `main.rs` of that guard is at 262 lines and three more pieces add checks | REVERSIBLE
- Proof is `cargo test --locked -p leko-pill --lib`, `cargo test --locked -p leko-voice --test model_list --test model_bar_guard` and `cargo test --locked -p leko-core --test banned_words`, all into `target/ladder`, with a limit of 1800 seconds | fast tests with no screen; the on-screen suites run once at the end with the user's yes | REVERSIBLE
