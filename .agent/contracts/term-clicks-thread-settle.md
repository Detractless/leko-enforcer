# Contract: term-clicks-thread-settle

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every placeholder part must be replaced with real text. `/contract open term-clicks-thread-settle` refuses a contract that is not complete.

## Goal

Vocabulary terms in the pill become plain clickable words with no hover popup: a click asks Maeve "What is TERM?" as a normal turn, and every live card from Wave 1.5 settles into one short agent bubble with an icon (for example "Showed 5 rules.") when its turn is archived, so the thread reads as a clean chat.

## Domains

Domains: ui

## Acceptance criteria

- AC-001: A term at rest has a 1 px dotted underline; while the pointer is over it the word gets a tint (white 0.10 dark, black 0.08 light, r=4), a brighter underline and the pointing-hand cursor, and the arrow cursor comes back when the pointer leaves; no popup panel opens, and the bubble size does not change.
  - evidence: `tests/ui/native/term-clicks.test.mjs "hovering_a_term_tints_it_and_opens_no_popup"`
  - breaker: the old tooltip panel still opens on hover, or the tint stays after the pointer leaves.
- AC-002: A single click on a term in a reply bubble sends one `footer_text` line on node `_composer` with the text "What is TERM?", shows it as a user bubble and gets Maeve's answer as a new turn, exactly like typing "What is TERM?" in the composer; the click no longer closes or opens the corner menu.
  - evidence: `tests/ui/native/term-clicks.test.mjs "clicking_a_term_sends_one_what_is_term_turn"`
  - breaker: a click on a term is swallowed by the corner menu, or a double click sends two questions.
- AC-003: Terms inside a live card's prompt and inspector values are underlined and clickable the same way; a click while a setup or edit card is live settles that card, and the answer's primary "Continue rule setup" or "Continue editing NAME" chip brings back a live card at the same step with the same staged changes.
  - evidence: `tests/ui/native/term-clicks.test.mjs "continue_chip_after_a_card_term_click_reopens_the_same_card"`
  - breaker: Continue opens an empty setup, or a term inside the inspector cannot be clicked.
- AC-004: While a live widget (`rules_e2`, `edit_card`, `delete_confirm`, `setup_e` or `picker_a2`) is open, its turn draws only the card: no settle summary such as "Showed 5 rules." and no reply bubble next to it.
  - evidence: `tests/ui/native/thread-settle.test.mjs "a_live_card_turn_draws_only_its_card"`
  - breaker: "Showed 5 rules." shows above or below a viewer that is still open.
- AC-005: When `Thread::archive` takes a turn whose card payload has a `settle` field, that turn draws one agent bubble (radii 10.5/10.5/10.5/2.5, padding 7 px by 11 px, 12 pt text, `p.bot_bubble` fill, `p.bot_border` stroke) that starts with a 12.5 px icon (list, apps, edit or trash) followed by the settle text, which wraps like any reply; the card's layers and inner lists are freed; a turn with no `settle` archives exactly as today.
  - evidence: `ui/src/native/thread/settle_bubble.rs "archived_card_turn_collapses_to_icon_and_summary_bubble"`
  - breaker: the archived turn keeps the full card, or a long rule name in the summary is cut off.
- AC-006: An outcome reply that carries an `icon` (check, trash, plus or x) draws that 12.5 px icon at the start of its agent bubble, both while live and after it is archived, and a reply with no icon draws as today.
  - evidence: `tests/ui/native/thread-settle.test.mjs "outcome_replies_start_with_their_icon"`
  - breaker: the icon shows while live but drops after the turn is archived.
- AC-007: The pill stays at or under 16 MB idle and 18 MB after thirty term hovers, thirty hovers on one open card grow memory by at most 1.5 MB, and the resting pill adds no timer while terms are on screen.
  - evidence: `tests/ui/native/cards/pill-native-term-hints.test.mjs "memory stays at or under 16 MB idle and 18 MB after thirty term hovers"`
  - breaker: each hover leaks a layer, so thirty hovers on one card grow memory by more than 1.5 MB.
- AC-008: `ui/src/native/term_hints/tooltip.rs` is deleted and no code under `ui/src/native` makes a panel for terms, `term_hints/` and `thread/` each hold at most 8 files of at most 349 lines, and `ui/src/native/card_flow.rs` gains no lines.
  - evidence: `tests/ui/native/thread-settle.test.mjs "tooltip_code_is_gone_and_thread_folders_stay_in_caps"`
  - breaker: the tooltip file stays behind unused, or settle code lands in a folder already at 8 files.

## Checklist coverage

- UI-1: a reply with no terms adds nothing, and a card payload with no `settle` archives as a normal reply bubble -> criterion:AC-005
- UI-2: typing or saying "What is TERM?" gives the same turn as clicking the term -> criterion:AC-002
- UI-3: settle text and long rule names wrap inside the bubble at the smallest and largest card size -> criterion:AC-005

## Edge cases

- A term that wraps across two lines tints both pieces, and a click on either piece sends one question -> criterion:AC-002
- A double click on a term sends one question, not two -> criterion:AC-002
- A term click while a delete confirmation is live settles it as "Asked to confirm deleting NAME." and deletes nothing -> criterion:AC-003
- An archived card turn scrolled back into view stays a settle bubble and never becomes a live card again -> criterion:AC-005
- A card payload with a broken or missing `settle` archives as a normal reply bubble with no icon -> criterion:AC-005
- Clicking a settle bubble to reopen its card -> out-of-scope: an archived turn is history, and Show Rules or Continue opens a fresh card

## Out of scope

- The definition text, the Continue chip and the `settle` wording in voice_rs (contract `rule-cards-voice-intake`).
- Drawing the live cards and the filled primary chip style (contract `rule-cards-native-drawing`).
- A trailing "?" glyph after a hovered term.

## Decisions

- Show the pointing-hand cursor and the tint on hover, with no trailing "?" | a glyph would push words or overlap the next word, and the bubble size must not change | REVERSIBLE
- Delete `term_hints/tooltip.rs` and its panel | Wave 1.5 has no hover popups, and it frees a file slot and memory | REVERSIBLE
- A term click sends the same `footer_text` composer line a typed question sends | voice already answers "what is X" through explain.rs, so no new voice action is needed | REVERSIBLE
- Keep the payload's `settle` on the Turn when `Thread::archive` runs | voice owns the wording and counts, and `card_flow.rs` needs no change because `take_turn` fills new Turn fields with defaults | REVERSIBLE
- Draw the summary bubble in the new `thread/settle_bubble.rs` | `bubble_layers.rs` is at 272 lines and `thread/` has room for exactly one more file | REVERSIBLE
- Move the hover and click tests into the new `term-clicks.test.mjs` | `pill-native-term-hints.test.mjs` is at its 349-line cap | REVERSIBLE
