# Contract: pill-grow

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. This contract is piece 3 of 3 in the queue `leko-pill`; the queue is opened with `/contract queue open leko-pill`.

## Goal
The bar grows out of the pill in 0.24 seconds and shrinks back into it in 0.24 seconds, so the pill and the bar read as one shape. Nothing keeps moving once it is done.

## Domains
Domains: ui
Verify-Timeout: 1800

## Acceptance criteria

### The steps
- AC-001: The grow starts as the pill's exact rect with corner 12 and ends 0.24 seconds later as the bar's exact rect with corner 22; in between, the width, the height and the corner only get larger, on the curve (0.22, 1, 0.36, 1), and when the bar did not have to move to stay on the screen the middle of the lower edge never moves.
  - evidence: ui/src/native/rest_pill/grow_steps.rs "the_grow_runs_from_the_pill_rect_to_the_bar_rect_in_a_quarter_second"
  - breaker: The shape starts at the wrong size or jumps at the end, so the pill and the bar look like two things swapped.
- AC-002: The shrink is the grow played backward: it starts as the bar's rect at whatever height the chat had, and ends 0.24 seconds later as the pill's exact rect with corner 12.
  - evidence: ui/src/native/rest_pill/grow_steps.rs "the_shrink_is_the_grow_played_backward_from_any_bar_height"
  - breaker: A tall chat shrinks from the 76 point size and the upper part of the chat is cut off in one frame.
- AC-003: The bar's contents (the model strip, the chat, the typing line with its caret) fade in over 0.12 seconds starting 0.10 seconds into the grow, and at the first step of the shrink they are gone; the word "Leko" is gone at the first step of the grow and is back when the shrink ends.
  - evidence: ui/src/native/rest_pill/grow_steps.rs "the_contents_fade_in_late_and_the_word_swaps_at_the_ends"
  - breaker: The typing line or the word "Leko" hangs outside the small growing shape.

### On the drawn layers
- AC-004: When the bar opens, by a click or by a spoken message, its shape gets a size, a place and a corner animation of 0.24 seconds each, and the old 0.30 second rise is not used.
  - evidence: ui/src/native/rest_pill/grow_layers.rs "opening_the_bar_plays_the_grow_and_not_the_old_rise"
  - breaker: The bar still slides up 32 points from under the pill, or the steps are computed and never put on the layers.
- AC-005: When the bar shuts, by "Exit", Esc or a quick tap of the shortcut, the shrink plays, and only when it ends is the pill drawn and the window back to the pill's size; the pill is never drawn next to a bar that is still shrinking.
  - evidence: ui/src/native/rest_pill/grow_layers.rs "shutting_the_bar_plays_the_shrink_and_then_shows_the_pill"
  - breaker: The window snaps to the pill's size at once, so the shrink is cut off and never seen.

### Clicks and keys while it moves
- AC-006: The words `stop` and `thread_end` are sent at the moment the bar is told to shut, not after the shrink, so speech stops at once.
  - evidence: ui/src/native/rest_pill/grow_steps.rs "shutting_sends_its_words_at_once_and_not_after_the_shrink"
  - breaker: The voice keeps reading the reply for a quarter second after "Exit".
- AC-007: A click on the shape while it shrinks opens the bar again, and it ends open; "Exit" or Esc while it grows ends shut; open, shut and open within 0.3 seconds ends open with one bar, and open and shut ends shut with one pill; no click or key is lost.
  - evidence: ui/src/native/rest_pill/grow_steps.rs "clicks_and_keys_during_a_grow_or_shrink_end_in_the_right_state"
  - breaker: Fast clicks leave a bar and a pill on screen together, or leave neither.
- AC-008: A spoken message that arrives while the pill is solid for listening grows the bar from the pill as a click does, and the pill is not left solid.
  - evidence: ui/src/native/rest_pill/grow_steps.rs "a_spoken_message_grows_the_bar_from_the_listening_pill"
  - breaker: The solid pill stays drawn under the open bar.

### Quiet when done
- AC-009: Once a grow or a shrink has ended nothing is scheduled: with the pill at rest the app has no next wake and no frame timer, and with the bar open and idle it has no more than it had before this piece.
  - evidence: ui/src/native/rest_pill/grow_steps.rs "nothing_is_scheduled_once_a_grow_or_shrink_has_ended"
  - breaker: A timer left running after the animation keeps the app redrawing 30 times a second for as long as it is open.
- AC-010: The animation adds no layer that stays: the resting pill holds the same count of drawing layers before a grow and after the shrink that follows.
  - evidence: ui/src/native/rest_pill/grow_layers.rs "a_grow_and_a_shrink_leave_no_layer_behind"
  - breaker: Each open and shut leaves one more unseen layer, and memory creeps up over a day.

### Guardrails
- AC-011: Every test name the finished bar contracts cite still exists in the file they cite.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "every_test_named_by_the_finished_bar_contracts_still_exists"
  - breaker: Moving the open animation out of `card_layers.rs` drops a test an approved contract points to.
- AC-012: Every code file this piece adds or changes has at most 349 lines, no folder it touches holds more than 8 code files, no em dash or en dash appears in them, no file is deleted but the ones named in piece 1, `Cargo.lock` gains no package, `ui/Cargo.toml` and `ui/src/native/card_flow.rs` are the same as in the main version, and nothing under the protected paths is changed.
  - evidence: voice_rs/tests/model_bar_guard/pill_rules.rs "the_grow_keeps_every_size_folder_dash_and_protected_path_rule"
  - breaker: `card_layers.rs` (340 lines) or `app.rs` (349) grows past the limit when the animation is wired in.

## Checklist coverage
- UI-1 -> out-of-scope: this piece adds no screen, only the move between the pill and the bar
- UI-2 -> criterion:AC-007
- UI-3 -> criterion:AC-002

## Derived checklist
Not used: this contract has Domain ui.

## Edge cases
- The bar had to move sideways to stay on the screen, so its middle is not the pill's middle -> AC-001
- The chat is 640 points tall when "Exit" is tapped -> AC-002
- A click lands on the shape halfway through the shrink -> AC-007
- "Exit" is tapped 0.1 seconds after the click that opened the bar -> AC-007
- A spoken message arrives during the shrink -> AC-007
- The theme changes during the grow -> out-of-scope: the shape takes the new colors at its next draw, as the bar does today
- The pill is dragged during the shrink -> out-of-scope: the pill takes no press until the shrink has ended, which is 0.24 seconds

## Out of scope
- The macOS "Reduce motion" setting. The app does not read it today for the 0.30 second rise either.
- Pictures of the middle of the animation from the no-screen picture mode. It draws the start and the end.
- Any other animation: lists, pages and chat bubbles move as they do today.
- A bounce, a shadow or a blur. The move is size, place, corner and fade only.
- Running the on-screen suites under `tests/ui/native/`. The anchor test that looks for the old rise is reworked in this piece and runs once at the end of the queue, only with the user's yes.
- The cause of the 2 older anchor failures. Their test is rewritten here and may or may not pass after; the report at the end says which.
- Joining the work into the main version and installing it over the live app. Each needs its own yes.

## Decisions
- The grow and the shrink take 0.24 seconds on the curve (0.22, 1, 0.36, 1), and the contents fade in from 0.10 seconds | the timing of the mock-up the user approved on 2026-12-24; the curve is the one the bar's rise uses today | REVERSIBLE
- The grow replaces the 0.30 second rise for every way the bar opens | one shape that opens two ways would look like two apps | REVERSIBLE
- The animation runs on Core Animation and adds no timer of its own | the stutter found in earlier work came from redrawing by timer | REVERSIBLE
- The sizes for each moment are plain math in a new file `ui/src/native/rest_pill/grow_steps.rs`, and the layer work is in `ui/src/native/rest_pill/grow_layers.rs` | math with no screen is tested fast; `card_layers.rs` is at 340 lines | REVERSIBLE
- The shut words are sent before the shrink starts | speech must stop the moment the user says so | REVERSIBLE
- This piece is last and the first two stand without it | if the animation shows a problem on screen it can be held back and the pill still works | REVERSIBLE
- Proof is `cargo test --locked -p leko-pill --lib`, `cargo test --locked -p leko-voice --test model_bar_guard` and `cargo test --locked -p leko-core --test banned_words`, all into `target/ladder`, with a limit of 1800 seconds | fast tests with no screen; the on-screen suites run once at the end with the user's yes | REVERSIBLE
