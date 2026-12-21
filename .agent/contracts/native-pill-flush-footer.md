# Contract: native-pill-flush-footer

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
When Maeve asks an open question, a quiet 31 px bar sits flush at the bottom of her reply card with the answers she will accept. The user can say an answer or click it, and a click or a typed answer becomes a plain user turn through the same engine as speech. The pill also stops animating as soon as Maeve finishes talking, even while the card stays open.

## Domains
Domains: ui
Verify-Timeout: 2400

## Acceptance criteria
- AC-001: The footer is 0 px tall and not drawn when the current reply has no options, and exactly 31 px tall when it has 1 or more; the card grows by exactly 31 px and the scroll viewport and fade move up by 31 px.
  - evidence: ui/src/native/footer/layout.rs "footer height is zero with no options and 31 with any"
  - breaker: An empty strip or a 1 px line shows under every reply, or the footer covers the last line of text.
- AC-002: With 1 or 2 options the footer splits the full card width into equal cells, with one 1 px hairline between 2 cells and none for 1.
  - evidence: ui/src/native/footer/layout.rs "one or two options split the width evenly with a hairline"
  - breaker: Two cells of different widths, or a hairline drawn at the card edge.
- AC-003: With 3 or more options the footer shows `[ ‹ | Label n/N | › ]` with 32 px chevron cells, 1 px dividers, and the counter always visible; a label too long for the center cell ends in an ellipsis.
  - evidence: ui/src/native/footer/layout.rs "three or more options show chevrons a label and a counter"
  - breaker: A long label such as "Most-used tab: averyverylongdomainname.com" pushes the counter or a chevron off the card.
- AC-004: The chevrons, the Left and Right arrow keys while the pill has key focus, and the scroll wheel move one option at a time and wrap from last to first and first to last; a trackpad scroll moves one option per 24 points of travel.
  - evidence: ui/src/native/footer/mode.rs "cycling moves one step and wraps both ways"
  - breaker: One trackpad swipe skips through all options, or the right chevron stops at the last option.
- AC-005: Clicking a cell, or the center cell in the 3+ layout, writes exactly one `{"action":"footer_pick","node":"ask_target_kind","id":"website"}` line (node and id of the open question and the picked option) to stdout per question; later clicks on the same question send nothing.
  - evidence: ui/src/native/footer/payload.rs "a pick is sent once per question"
  - breaker: A double click sends two picks and Maeve answers the question twice.
- AC-006: Voice reads `footer_pick`, `footer_text` and `footer_file` lines from the pill, turns each into a plain user turn through the Contract 1 text-turn function, and the reply matches saying the same answer.
  - evidence: voice_rs/tests/pill_footer_bridge/main.rs "a footer pick becomes the same plain turn as speech"
  - breaker: The voice reader only forwards the action word, so the option id is lost and Maeve asks the question again.
- AC-007: Chat bubbles never hold a button, and the user bubble for a picked or typed answer shows only the answer text with no "clicked", "typed" or "said" label.
  - evidence: tests/ui/native/pill-native-footer.test.mjs "no buttons in bubbles and a picked answer is a plain bubble"
  - breaker: The option labels are drawn as buttons inside Maeve's bubble, or the user bubble reads "Clicked: Website".
- AC-008: Picking a `type` option morphs the footer into `[ ‹ | text input | Apply ↵ ]`; Enter or Apply sends one `{"action":"footer_text","node","id","text"}` line, and Escape or ‹ returns to the option view without sending.
  - evidence: ui/src/native/footer/mode.rs "type mode submits on enter and returns on escape"
  - breaker: Escape sends the half-typed text, or Enter with an empty box sends an empty turn.
- AC-009: The panel can become key only while the type input is active and gives it up the moment type mode ends; the app in front stays in front (no `activateIgnoringOtherApps`), and the term-help AC-012 click-through rules still hold.
  - evidence: tests/ui/native/pill-native-footer.test.mjs "the panel takes keys only while typing and the front app stays in front"
  - breaker: After one typed answer the pill keeps key focus and swallows the user's keystrokes in their editor.
- AC-010: Picking an `upload` option opens a file picker limited to `.txt` and `.csv`; choosing a file sends one `{"action":"footer_file","node","id","path"}` line, and Cancel sends nothing and returns to the options.
  - evidence: tests/ui/native/pill-native-footer.test.mjs "the upload picker sends a path and cancel sends nothing"
  - breaker: Cancel sends an empty path and Maeve says "I couldn't read ."
- AC-011: A new reply replaces the footer and resets it to option 1; closing the card clears it; a barge-in or a new spoken turn closes type mode and gives up key focus.
  - evidence: ui/src/native/footer/mode.rs "a new reply resets the footer and barge in closes type mode"
  - breaker: The previous question's options stay under a new reply, so a click answers the wrong question.
- AC-012: Showing, hiding or morphing the footer never moves the pill: its frame origin stays on the same pixel before and after.
  - evidence: tests/ui/native/pill-native-footer.test.mjs "the pill stays on its pixel when the footer appears"
  - breaker: The card grows downward and drags the pill 31 px up the screen.
- AC-013: Every footer color comes from the existing monochrome palette, and the mono palette test scans `ui/src/native/footer/`.
  - evidence: tests/ui/test-pill-mono-palette.mjs "the footer uses only palette colors"
  - breaker: A blue accent color is hardcoded for the selected cell.
- AC-014: The pill returns to its resting look and stops its 30 fps animation as soon as spoken audio ends, even while the reply card stays open; the card's own fade still works on dismiss.
  - evidence: ui/src/native/controller/speech_rest.rs "the pill stops animating when speech ends and the card stays open"
  - breaker: `visual_state` keeps returning "speaking" while `hold_spoken` is set, so the waves run until the card closes.
- AC-015: The footer is quiet and small: a pill with an open card and a 4-option footer uses at most 30 ms CPU over 30 s idle, at most 12 MB total idle `phys_footprint`, and at most 14 MB after 30 open-close cycles, and adds no repeating timer.
  - evidence: tests/ui/native/pill-native-footer.test.mjs "the footer adds no idle cpu timers or memory growth"
  - breaker: A redraw timer ticks the footer 60 times a second while nothing changes.
- AC-016: Every option can also be spoken, so the footer is never the only way to answer, and the arrow keys and Enter work while the pill has key focus.
  - evidence: voice_rs/tests/pill_footer_bridge/main.rs "every footer option can also be answered by voice"
  - breaker: The "Most-used tab" option has no spoken form, so a user who cannot click cannot pick it.
- AC-017: A missing, malformed or oversized `footer` field (more than 12 options, an unknown mode, a label over 80 characters) shows the reply card without a footer and logs one line; the pill does not crash.
  - evidence: ui/src/native/footer/payload.rs "a broken footer payload shows the card without a footer"
  - breaker: A footer with `"mode":"voice"` panics the pill and the card never appears.
- AC-018: At the smallest card size (one short line) and at the largest (max height with scrolling text) the footer stays fully visible and readable, and its labels use the card's body font size.
  - evidence: ui/src/native/footer/layout.rs "the footer stays visible at the smallest and largest card"
  - breaker: When the card hits its max height the footer is pushed below the visible area.
- AC-019: New pill code lives in `ui/src/native/footer/` and `ui/src/native/controller/`, with at most 349 lines per file and 8 code files per folder; `card_flow.rs` and `voice_rs/src/main.rs` do not grow; `ui/src/native/footer` is added to the guardrail folder list; `Cargo.lock` gains no package; and no file in `src/blocker-extension/`, `src/page-regions/regions.mjs` or `enforcers/` changes.
  - evidence: voice_rs/tests/guardrails.rs "code layout and protected paths hold"
  - breaker: The footer is wedged into `card_flow.rs`, which is already at 349 lines.

## Checklist coverage
- UI-1 -> criterion:AC-017
- UI-2 -> criterion:AC-016
- UI-3 -> criterion:AC-018

## Edge cases
- A reply with 1 option (the "Add seal" button after a rule is applied) -> AC-002
- 12 options from a long app list -> AC-003
- The user clicks a footer option while Maeve is still speaking -> AC-005
- A new reply arrives while the type box is open with half-typed text -> AC-011
- The user presses Escape while the file picker is open -> AC-010
- A Magic Mouse sends many tiny scroll events -> AC-004
- The pill runs on a second monitor with a different scale -> AC-012
- Voice is muted, so the reply has no audio but the card shows -> AC-014
- The file picker itself takes focus while open -> out-of-scope: macOS gives the picker focus; focus returns to the previous app when it closes (decision Q7)
- Dark and light system appearance -> AC-013

## Out of scope
- What the options say and which nodes have them (Contract 1), and where tab candidates and list parsing come from (Contract 2).
- Drag and drop of a list file onto the pill.
- Any change to the tooltip or term-hint behavior beyond keeping AC-012 of term-help true.

## Decisions
- Footer code in `ui/src/native/footer/` (layout, options, mode, payload, footer_layers, type_field, upload_panel) with glue in `controller/footer_actions.rs` | `ui/src/native/` already holds 8 files and `card_flow.rs` has zero lines free | REVERSIBLE
- Fix the animation in `visual_state`, moved to `controller/speech_rest.rs`, and keep `hold_spoken` for the dismiss fade | the root cause is `controller.rs:71`, and clearing `hold_spoken` would break the fade | REVERSIBLE
- Pill to voice lines `footer_pick`, `footer_text`, `footer_file`, and voice forwards the raw line from a reader moved into `voice_rs/src/conversation/` | today only the action word is forwarded and `main.rs` is at 348 lines | REVERSIBLE
- Arrow keys cycle only when the pill already has key focus; chevrons and the scroll wheel always work | the panel must stay non-activating, so it cannot hear arrows while another app is in front | REVERSIBLE
- The text input is a real NSTextField subview shown only in type mode | the panel draws with layers only, and layers cannot take typed text | REVERSIBLE
- Test hook `LEKO_PILL_DEBUG` plus `LEKO_PILL_TEST_OPEN_PATH` skips the real file picker in tests | the on-screen suite cannot click inside a system file dialog | REVERSIBLE
- The on-screen native suite runs once, in this contract's closing run, on a release pill build | it takes about 5 to 6 minutes and needs hands off the machine | REVERSIBLE
