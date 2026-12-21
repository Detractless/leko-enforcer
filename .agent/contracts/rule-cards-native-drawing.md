# Contract: rule-cards-native-drawing

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every placeholder part must be replaced with real text. `/contract open rule-cards-native-drawing` refuses a contract that is not complete.

## Goal

The native pill draws the Wave 1.5 unified cards on the live turn, replacing the Wave 1 two-column form and five-column table: Rule Setup Option E (progressive rail), Rules Viewer Option E2 (search, list with live toggles, inspector), the Edit Rule and Delete Confirmation cards, and the multi-app and multi-website Picker Option A2, all as Core Animation layers driven by the payloads from contract `rule-cards-voice-intake`.

## Domains

Domains: ui

## Acceptance criteria

- AC-001: Every live card is one container 540 px wide at x=20 with radii 10.5/10.5/10.5/2.5, `p.bot_bubble` fill and a 1 px `p.bot_border` stroke, holding Maeve's 12 pt prompt in a top section padded 11 px 14 px, a 1 px hairline (white 0.08 dark, black 0.08 light), and a bottom section padded 11 px 14 px 12 px 14 px; the live turn draws no separate reply bubble above the card, and a payload it cannot read draws no card and leaves a normal reply bubble.
  - evidence: `ui/src/native/inline_rules/card_shell/shell_layout.rs "card_is_540_wide_with_prompt_hairline_and_body"`
  - breaker: the prompt is drawn as its own bubble above the card, or the hairline is opaque.
- AC-002: Rule Setup E draws a connected vertical rail (1 px `p.close_border` line, 12x12 nodes: done is filled `p.ink` with a check, active is hollow with a `p.ink` border) showing only the finished steps and the active step in the order asked; clicking a finished step sends `jump:FIELD`; at the review stage a bottom bar shows Cancel and a primary Save Rule pill.
  - evidence: `ui/src/native/inline_rules/rule_setup/setup_layout.rs "rail_shows_done_and_active_steps_only_and_review_bar"`
  - breaker: a step not yet asked shows on the rail, or a click on a done node sends nothing.
- AC-003: Rules Viewer E2 draws the summary prompt, a full-width 30 px search (r=8, #151515 dark or #FAFAFA light fill, `p.border` stroke, placeholder "Search N rules...", an x clear button when not empty), a hairline, then a 212 px list, a 1 px vertical hairline and a 327 px inspector with a minimum height of 192 px; list rows are 32 px with r=7, the selected row is filled `p.user_bubble` with a `p.listen_border` stroke, names end in an ellipsis, sealed rows show an 11 px lock, and a search with no match shows "No rules match".
  - evidence: `ui/src/native/inline_rules/rules_viewer/viewer_layout.rs "panes_are_212_and_327_with_32px_rows_and_empty_state"`
  - breaker: the panes overlap at 540 px, or an empty search leaves a blank list with no message.
- AC-004: Each list row has a 30x17 toggle (on: `p.ink` track with a `p.fill` knob on the right; off: surface track with a `p.muted` knob on the left; sealed rows at 0.6 opacity) that sends `toggle:rule-NNN`, and the live viewer updates in place on an `in_place` reply with no new turn; the inspector header reads "NAME · On", "Off" or "Sealed" with 26x26 r=7 Pencil and Trash buttons (Trash at 0.45 opacity when sealed) that send `edit:rule-NNN` and `delete:rule-NNN`, above Label and Value rows for Target, Schedule, Penalty, Seal and Pass that wrap and never truncate.
  - evidence: `tests/ui/native/rule-cards.test.mjs "viewer_toggle_updates_in_place_and_buttons_send_actions"`
  - breaker: a toggle click creates a new turn, or a long schedule value is cut off in the inspector.
- AC-005: Clicking an inline search box (viewer or picker) puts the one composer text field into search mode: the typed text shows only in the inline box with a drawn caret and filters the list on every key; Return sends no turn (in the picker it adds the typed text as a checked custom target when nothing matches); Escape first clears the text and then leaves search mode; letter jumps and dictation fill are off in search mode; no second NSTextField or NSTextView is made.
  - evidence: `tests/ui/native/rule-cards.test.mjs "inline_search_filters_without_sending_a_turn"`
  - breaker: Return in the search box sends the filter text to Maeve as a user turn.
- AC-006: A wheel over the viewer list (up to about 176 px tall) or the picker checklist (at most 164 px tall) scrolls only that list inside a clipped layer, the thread does not move, row hit tests follow the list offset, and a wheel anywhere else scrolls the thread as before.
  - evidence: `ui/src/native/inline_rules/card_shell/inner_scroll.rs "wheel_over_a_list_moves_only_the_list_and_hits_follow"`
  - breaker: the thread scrolls under the pointer while it is over the list, or a click lands on the wrong row after the list scrolled.
- AC-007: The Edit Rule card draws a rail over Name, Target, Schedule, Penalty, Seal and Pass; locked fields show an 11 px lock at 0.52 opacity and do not expand; clicking an editable row expands its inline choice pills from the payload, picking one sends `set:FIELD:CHOICE`, and the bottom bar shows "N changes ready", Cancel and a primary Save Changes. The Delete Confirmation card asks "Are you sure you want to delete NAME?", shows a Target and Schedule box, and its Cancel and primary "Delete NAME" buttons send the `confirm_delete` no and yes picks.
  - evidence: `ui/src/native/inline_rules/edit_cards/edit_layout.rs "locked_rows_do_not_expand_and_bottom_bar_counts_changes"`
  - breaker: a locked field expands and offers a loosening choice.
- AC-008: Picker A2 draws the prompt, a hairline, a 30 px search ("Search N apps..." or "Search open tabs or filter sites..."), and a 2-column checklist of 28 px rows with 14x14 r=4 checkboxes, a faint `Running` or `Active tab` tag, and checked rows filled `p.user_bubble` with a `p.listen_border` stroke; the bottom bar shows the chosen names joined by commas and a primary "Use N Apps" or "Use N Websites" pill that sends one `footer_targets` line with every chosen id, is dimmed and sends nothing at 0, and the ‹ n/N › chevron row is hidden while the picker is live.
  - evidence: `tests/ui/native/target-picker.test.mjs "use_n_apps_sends_every_checked_id_in_one_line"`
  - breaker: the pill sends one line per app, or the chevron row still pages apps one by one under the picker.
- AC-009: A footer option with `primary: true` draws as a filled `p.ink` chip with `p.fill` text, and every card action (Save Rule, Save Changes, Delete NAME, Use N, toggle, Edit, Delete, Cancel) also has a composer chip or a typed or spoken command, so no action needs the mouse.
  - evidence: `tests/ui/native/rule-cards.test.mjs "every_card_action_has_a_chip_and_primary_chips_are_filled"`
  - breaker: Save Rule exists only as a card button with no chip.
- AC-010: All card drawing is Core Animation layers with no shadow and only the grey palette, and `ui/src/native/card_flow.rs`, `voice_rs/src/main.rs` and `voice_rs/src/replies.rs` gain no lines against the queue base 39d79f3.
  - evidence: `tests/ui/native/rules-layout.test.mjs "monochrome_layers_and_near_cap_files_untouched"`
  - breaker: a shadow or colored pixel is drawn, or a near-cap file grows.
- AC-011: `ui/src/native/inline_rules/` keeps at most 8 files and holds only the feature subfolders card_shell, rule_setup, rules_viewer, edit_cards and rule_targets, each with at most 8 files of at most 349 lines; the Wave 1 files form_layers.rs, form_layout.rs, table_layers.rs and table_layout.rs and the tests rule-form.test.mjs and rules-table.test.mjs are gone.
  - evidence: `tests/ui/native/rules-layout.test.mjs "inline_rules_folder_stays_within_file_and_folder_caps"`
  - breaker: a new file lands directly in `native/` or `footer/`, both already at 8 of 8.

## Checklist coverage

- UI-1: no rules, no search match and an unreadable payload each have a visible state, and the payload arriving is the loading state -> criterion:AC-003
- UI-2: every card action has a composer chip or a typed or spoken command -> criterion:AC-009
- UI-3: inspector values wrap, list and checklist names end in an ellipsis, and every card fits the fixed 600x560 card -> criterion:AC-004

## Edge cases

- A viewer with more rules than fit scrolls inside the list and keeps the selected row in view -> criterion:AC-006
- A search with no match shows "No rules match" and the inspector keeps the selected rule -> criterion:AC-003
- An unknown or malformed payload draws no card and the reply shows as a normal bubble -> criterion:AC-001
- Long app names in the 2-column checklist end in an ellipsis and never overlap the tag -> criterion:AC-008
- Escape in search mode clears the text first and leaves search mode second, so one key press never closes the card with text in the box -> criterion:AC-005
- Typing with an input method or selecting text in the inline search box -> out-of-scope: the shared field keeps the full text but the inline box mirrors plain text and a caret only

## Out of scope

- Building the card payloads and handling the picks in voice_rs (contract `rule-cards-voice-intake`).
- Clickable vocabulary terms, removing the hover tooltip, and collapsing archived cards into summary bubbles (contract `term-clicks-thread-settle`).
- The legacy non-native rule parsing in `ui/src/card.rs`.

## Decisions

- Reuse the one composer text field in a search mode and mirror its text into the inline box | one focus owner, no AppKit view that must follow the scroll and the fade mask, and the layout guard bans AppKit views in inline_rules | REVERSIBLE
- A wheel over an inner list never passes on to the thread | scrolling stays predictable, like the composer field today | REVERSIBLE
- New code goes in the feature subfolders card_shell, rule_setup, rules_viewer, edit_cards and rule_targets under `ui/src/native/inline_rules/` | `native/` and `footer/` are at 8 of 8 and every folder name shares card or rule with this slug | REVERSIBLE
- Retire the Wave 1 form and table files and their two tests | the views they draw are replaced, and git keeps the old files | REVERSIBLE
- Move the rules-layout baseline from c34c0c1 to 39d79f3 and allow feature subfolders | the bugfix pass already changed main.rs and replies.rs after c34c0c1, so the old guard is red on main | REVERSIBLE
- One icon file with point tables in a 24-unit box (check, trash, plus, x, list, apps, pencil, lock, toggle, checkbox) | it copies the thumb_row and corner_capsule stroke pattern and tests headless | REVERSIBLE
