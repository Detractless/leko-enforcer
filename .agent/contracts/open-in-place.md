# Contract: open-in-place

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. This contract is piece 2 of 3 in the queue `leko-pill`; the queue is opened with `/contract queue open leko-pill`.

## Goal
A click on the pill opens the bar on the pill's own spot, growing upward, and the pill is not drawn while the bar is open. "Exit" shuts the bar back to the pill and the app keeps running.

## Domains
Domains: ui
Verify-Timeout: 1800

## Acceptance criteria

### Where the bar opens
- AC-001: With room around the pill, the open bar (348 points wide) is centred on the pill's middle from left to right, its lower edge is level with the pill's lower edge, and as the chat gets taller it grows upward while its lower edge stays where it is; this holds at 6 spots across the screen.
  - evidence: ui/src/corner_column/open_in_place.rs "the_bar_opens_centred_on_the_pill_with_level_lower_edges_and_grows_upward"
  - breaker: The bar still opens in the lower right corner of the screen, far from the pill.
- AC-002: Near a screen edge the bar moves the shortest way so that all of it lies 16 points inside the screen: sideways near the left or right edge, up near the foot, and down when the pill sits high and there is no room above; this holds in all 4 corners and at the middle of all 4 edges.
  - evidence: ui/src/corner_column/open_in_place.rs "near_an_edge_the_bar_moves_the_shortest_way_to_stay_sixteen_points_inside"
  - breaker: With the pill at the right edge half of the bar opens off the screen, or with the pill under the menu bar the bar opens above the top of the screen.
- AC-003: The bar is never taller than 640 points or than the screen less 32 points, a longer chat scrolls inside it, and on a screen 800 by 500 the whole bar is on the screen.
  - evidence: ui/src/corner_column/open_in_place.rs "a_long_chat_stops_at_the_limit_and_a_small_screen_keeps_all_of_the_bar"
  - breaker: A long reply pushes the top of the chat off the screen where it cannot be read.
- AC-004: With two screens the bar opens on the screen the pill is on and is measured against that screen's edges.
  - evidence: ui/src/corner_column/open_in_place.rs "the_bar_opens_on_the_screen_the_pill_is_on"
  - breaker: The pill sits on the second screen and the bar opens on the first.
- AC-005: The `threadCorner` setting has no effect: with `bottom-right`, with `bottom-left` and with no value the bar opens at the same place, and a settings file with any of the three still loads.
  - evidence: ui/src/corner_column/open_in_place.rs "the_corner_setting_no_longer_moves_the_bar"
  - breaker: An old settings file with `bottom-left` sends the bar to the left corner of the screen.

### The pill while the bar is open
- AC-006: While the bar is open the pill is not drawn and takes no click; when the bar shuts the pill is back at the exact spot it had, and opening and shutting never writes `pill-position.json`.
  - evidence: ui/src/native/rest_pill/pill_press_tests.rs "the_pill_is_hidden_while_the_bar_is_open_and_comes_back_to_the_same_spot"
  - breaker: The pill is drawn over the typing line, or it comes back 10 points away because the bar had moved to stay on the screen.
- AC-007: The window covers only the pill at rest and only the bar while it is open; a click outside both goes to the app under it, and a click in a gap between two chat bubbles does not.
  - evidence: ui/src/corner_column/placement.rs "a_click_outside_the_pill_and_the_column_passes_through_and_a_gap_between_bubbles_does_not"
  - breaker: An unseen window as tall as the screen sits over other apps and swallows their clicks.
- AC-008: A click on the pill opens the bar with the caret in the typing line, so typing and Esc work at once; a bar opened by a spoken message does not take the keyboard from the app in front.
  - evidence: ui/src/native/rest_pill/pill_press_tests.rs "a_click_on_the_pill_asks_for_the_caret_and_a_spoken_message_does_not"
  - breaker: After a click Esc does nothing because the bar never got the keyboard, or a spoken message steals the keys from the document the user is typing in.

### Shutting the bar back to the pill
- AC-009: A tap on "Exit", or Return on it, shuts the Settings page and the bar and shows the pill; it sends `stop` when a reply is still running and `thread_end` once, it never sends `app_exit`, and a second tap or key press sends nothing.
  - evidence: ui/src/native/settings_pages/page_rows.rs "exit_shuts_the_bar_to_the_pill_and_sends_no_app_exit"
  - breaker: "Exit" still quits the bar and the voice service until the next login.
- AC-010: No code under `ui/src` sends the word `app_exit` any more, and the voice service's own quit steps and their 3 tests are still there, unused and unchanged.
  - evidence: voice_rs/tests/model_bar_guard/pill_rules.rs "nothing_in_the_bar_sends_app_exit_and_the_quit_steps_stay_unused"
  - breaker: A second path, such as Return on the lit row, still sends `app_exit`, or the quit steps are deleted and a later "Quit" has to be built again.
- AC-011: Esc shuts one thing at a time (the Models page, then the Settings page or an open list, then the bar), and a tap of the shortcut of 200 ms or less shuts the bar; both show the pill and send `thread_end` once.
  - evidence: ui/src/native/rest_pill/pill_press_tests.rs "esc_and_a_quick_shortcut_tap_each_shut_the_bar_to_the_pill"
  - breaker: With the pill hidden there is no click target left to shut the bar, and the keys do not shut it either.
- AC-012: A click somewhere else on the screen does not shut the bar; it only folds an open list, as today.
  - evidence: ui/src/native/rest_pill/pill_press_tests.rs "a_click_elsewhere_folds_a_list_and_leaves_the_bar_open"
  - breaker: The bar and the chat in it vanish whenever the user clicks into another app.
- AC-013: After "Exit" the app is still running: a later click on the pill opens an empty bar, and a spoken message opens the bar with that message.
  - evidence: ui/src/native/rest_pill/pill_press_tests.rs "after_exit_a_click_or_a_spoken_message_opens_the_bar_again"
  - breaker: "Exit" leaves the bar in a closed state that no click can open again.
- AC-014: The "Exit" row looks as it did: red word and icon (0xFF6259 dark, 0xC4261D light), last row under the thin line, and every other pixel of the Settings page is neutral gray.
  - evidence: ui/src/pill_probes/page_scenes.rs "the_settings_page_is_gray_except_the_red_exit_row_in_dark_and_light"
  - breaker: Changing what the row does also changes its place or its color.

### Record and guardrails
- AC-015: `docs/vocab/USER_VOCABULARY.md` says that "Exit" shuts the bar back to the pill and the app keeps running, names the pill as what shows at rest, has no line that says "Exit" ends the voice service, and the banned words check passes.
  - evidence: voice_rs/tests/model_bar_guard/pill_rules.rs "the_vocabulary_says_exit_shuts_the_bar_back_to_the_pill"
  - breaker: The one vocabulary still tells the reader that "Exit" unloads the launch entry.
- AC-016: Every test name the finished bar contracts cite still exists in the file they cite, with one named change: `exit_sends_app_exit_once_and_closes_the_card` is replaced by `exit_shuts_the_bar_to_the_pill_and_sends_no_app_exit` in the same file, and the check fails if the new test is missing.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "every_test_named_by_the_finished_bar_contracts_still_exists"
  - breaker: The old test keeps its name and now checks the opposite of what its name says, or the check is loosened so any cited test may go missing.
- AC-017: Every code file this piece adds or changes has at most 349 lines, no folder it touches holds more than 8 code files, no em dash or en dash appears in them, no file is deleted but the ones named in piece 1, `Cargo.lock` gains no package, `ui/Cargo.toml` and `ui/src/native/card_flow.rs` are the same as in the main version, and nothing under the protected paths is changed.
  - evidence: voice_rs/tests/model_bar_guard/pill_rules.rs "the_bar_in_place_keeps_every_size_folder_dash_and_protected_path_rule"
  - breaker: `app.rs` (349 lines) or `footer_window.rs` grows past the limit when the new placement is wired in.

## Checklist coverage
- UI-1 -> out-of-scope: this piece adds no screen; the bar's own empty, working and error looks are unchanged
- UI-2 -> criterion:AC-011
- UI-3 -> criterion:AC-003

## Derived checklist
Not used: this contract has Domain ui.

## Edge cases
- The pill sits 6 points from the right edge of the screen -> AC-002
- The pill sits 45 points under the top of the screen -> AC-002
- The chat grows past the room above the pill -> AC-003
- "Exit" is tapped twice quickly -> AC-009
- "Exit" is tapped while a reply is being spoken or a tool is working -> AC-009
- Esc is pressed right after a click on the pill, before anything is typed -> AC-008
- A spoken message arrives while the user types in another app -> AC-008
- A screen is unplugged while the bar is open on it -> out-of-scope: the pill moves to a screen that is there, as today, and the bar follows it at its next change
- The user wants to move the bar while it is open -> out-of-scope: only the pill is dragged; shut the bar, drag the pill, open it again

## Out of scope
- A way to quit the app from the app. After this piece it stops only by logging out or from Activity Monitor; the voice service's quit steps stay so a "Quit" can be added later.
- Removing the `threadCorner` setting, its command `leko settings thread-corner` and the code that reads it. They stay and change nothing on screen.
- Opening an empty bar with the keyboard alone.
- Keeping the chat after the bar shuts. Shutting the bar clears the chat, as every way of shutting it does today.
- The grow and shrink animation (piece 3). In this piece the bar appears and goes at once.
- Running the on-screen suites under `tests/ui/native/`. The files that expect the bar in a screen corner or expect `app_exit` are reworked in this piece and run once at the end of the queue, only with the user's yes.
- The older failures (memory limit, keys after a sent answer, the 2 anchor tests) and their causes.
- Joining the work into the main version and installing it over the live app. Each needs its own yes.

## Decisions
- The bar opens on the pill's spot and the pill is not drawn while it is open | the mock-up the user approved on 2026-12-24; the user's words: "you click the pill and it expands into what the current container looks like today" | REVERSIBLE
- Near a screen edge the bar moves the shortest way to stay 16 points inside the screen, down as well as sideways | approved choice 2; one rule for every edge, and 16 points is today's distance from the screen edge | REVERSIBLE
- The `threadCorner` setting is still read and saved and nothing uses it | approved choice 4; removing the command would touch the command line program for no gain on screen | REVERSIBLE
- "Exit" shuts the bar to the pill on the path Esc uses and sends no `app_exit` | the user's words: "when you click exit, it turns back into the pill. It doesn't like exit the whole UI or the app" | REVERSIBLE
- The voice service's quit steps in `voice_rs/src/settings_exit/app_exit.rs` and their tests stay, unused | approved choice 10; older guards require those files and a later "Quit" needs them | REVERSIBLE
- A click on the pill puts the caret in the typing line; a spoken message does not | measured in the code: the bar gets the keyboard only after a click on the typing line, so Esc would not shut a bar that was just opened | REVERSIBLE
- A click elsewhere does not shut the bar | approved choice 8; it is today's behavior and shutting clears the chat | REVERSIBLE
- The finished contract `settings-rows` is not edited; its points AC-008 to AC-011 about quitting are replaced by this contract | a locked contract is never changed by hand | REVERSIBLE
- The cited test `exit_sends_app_exit_once_and_closes_the_card` is replaced by name through one named pair in the guard | keeping a test whose name says the opposite of what it checks would mislead the next reader | REVERSIBLE
- The placement math lives in a new file `ui/src/corner_column/open_in_place.rs`; the six corner tests in `placement.rs` are rewritten for the new place | `placement.rs` holds the old corner rule and the contract that cited those tests was dropped | REVERSIBLE
- Proof is `cargo test --locked -p leko-pill --lib`, `cargo test --locked -p leko-voice --test app_exit --test model_bar_guard` and `cargo test --locked -p leko-core --test banned_words`, all into `target/ladder`, with a limit of 1800 seconds | fast tests with no screen; the on-screen suites run once at the end with the user's yes | REVERSIBLE
