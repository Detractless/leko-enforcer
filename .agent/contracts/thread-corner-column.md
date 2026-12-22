# Contract: thread-corner-column

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open thread-corner-column` refuses a contract that is not complete.

## Goal
The chat thread stops being a 600 pt wide box in the middle of the screen and opens as a 340 pt wide column in a bottom corner, like a phone chat. No box is drawn around it: only the bubbles, tables, chips, thumbs and a one line message bar show, each on its own solid backing, so the screen behind stays visible between and around them.

## Domains
Domains: ui, data
Verify-Timeout: 1800

## Acceptance criteria

### Place and size
- AC-001: With `threadCorner` at `bottom-right`, the thread is a column exactly 340 pt wide whose right edge is 16 pt from the right edge of the usable screen area (the screen less the menu bar and the Dock) and whose bottom edge is 16 pt above the bottom of that area; it is only as tall as its content, grows upward as the thread grows, and is never taller than 640 pt.
  - evidence: ui/src/corner_column/placement.rs "the_column_sits_sixteen_points_from_the_bottom_right_corner_and_grows_upward"
  - breaker: The column is still centred on the pill, is wider than 340 pt, grows downward off the screen, or passes 640 pt.
- AC-002: With `threadCorner` at `bottom-left`, the same column sits with its left edge 16 pt from the left edge of the usable screen area, and nothing inside it is mirrored: user bubbles stay on the right, replies on the left, and the corner capsule stays at the column's top right.
  - evidence: ui/src/corner_column/placement.rs "the_left_corner_puts_the_column_sixteen_points_from_the_left_edge"
  - breaker: The left setting is ignored, the column hangs off the left edge, or the bubbles swap sides.
- AC-003: The column never covers the pill: when the pill's left to right span overlaps the column's, a pill in the lower half of the usable screen area pushes the column up so its bottom is 8 pt above the pill, and a pill in the upper half keeps the column at the bottom and stops its top 8 pt below the pill.
  - evidence: ui/src/corner_column/placement.rs "the_column_never_covers_the_pill_and_keeps_eight_points_from_it"
  - breaker: A pill parked in the column's corner is hidden under the message bar, or the two touch.
- AC-004: On a small screen the column is never taller than the room it has (the usable height less 16 pt at the top and 16 pt at the bottom, less the pill's share under AC-003), every point of it stays inside the usable area of the screen that holds the pill, and a thread taller than that room scrolls inside the column.
  - evidence: ui/src/corner_column/placement.rs "a_small_screen_shortens_the_column_and_keeps_all_of_it_on_screen"
  - breaker: The top of a long thread is pushed under the menu bar or off the screen, or the column opens on a screen the pill is not on.
- AC-005: The pill stays on its exact spot (0 px) while the column opens, grows, shrinks and closes, with the pill at each of its 6 anchors and the column in either corner.
  - evidence: ui/src/corner_column/placement.rs "the_pill_keeps_its_exact_spot_while_the_column_opens_grows_and_closes"
  - breaker: The larger window that now spans the pill and the far corner nudges the pill by a pixel.
- AC-006: A click or scroll at a point outside both the pill and the column goes to the app behind, also where the larger window lies between them; a click or scroll anywhere inside the column's rectangle, including the gap between two bubbles, is taken by the column.
  - evidence: ui/src/corner_column/placement.rs "a_click_outside_the_pill_and_the_column_passes_through_and_a_gap_between_bubbles_does_not"
  - breaker: The clear window between the pill and the corner swallows clicks meant for the app behind, or scrolling stops working between bubbles.

### No box, solid parts
- AC-007: Nothing is drawn behind or around the parts: the column's own background is fully clear and it has no border and no shadow, in the idle, thinking and replying states, in dark and in light; while Maeve is thinking the reply text still pulses as it does today.
  - evidence: ui/src/native/thread/column_parts/mod.rs "the_column_draws_no_box_fill_border_or_shadow_in_any_state"
  - breaker: The dark box or its outline is still drawn, or the outline comes back in the thinking state.
- AC-008: The user bubble, the reply bubble, a table, the thumbs row, each chip, the message bar and the corner capsule are each drawn on their own fully solid backing (alpha 1.0), so no text sits directly on the screen behind.
  - evidence: ui/src/native/thread/column_parts/part_backing.rs "every_part_of_the_column_has_a_fully_solid_backing"
  - breaker: A table or the thumbs are left floating as bare text over the wallpaper, or a bubble is see-through and unreadable over a bright window.
- AC-009: Each solid backing has the color the part shows today, which is the part's see-through gray laid over the card fill, within 1 step of 255 per channel, for the user bubble and the reply bubble in dark and in light, and every one of these colors is a neutral gray.
  - evidence: ui/src/native/palette.rs "flat_part_colors_equal_the_old_see_through_grays_laid_over_the_card_fill"
  - breaker: Bubbles turn visibly lighter or darker than today's, the light theme gets dark bubbles, or a tinted color slips in.
- AC-010: A thread taller than its room still fades out at the top and at the bottom over the same lengths as today, now to fully clear so the screen behind shows through the fade; the top fade is absent at the very top, the bottom fade at the very bottom, and no scrollbar is drawn.
  - evidence: ui/src/native/thread/column_parts/mod.rs "an_overflowing_thread_fades_to_clear_at_the_top_and_bottom_with_no_scrollbar"
  - breaker: Bubbles are cut with a hard edge, the fade shows a dark band where the box used to be, or a scrollbar appears.

### Parts fit the column
- AC-011: Every bubble lies between x = 12 and x = 328 of the column: a user bubble is at most 90 percent of the 316 pt content width and ends at x = 328, a reply bubble is at most 88 percent and starts at x = 12, and long text wraps onto more lines with none of it cut off.
  - evidence: ui/src/native/thread/column_parts/mod.rs "bubbles_fit_the_316_point_content_width_and_keep_their_sides"
  - breaker: A bubble is laid out for the old 540 pt width and runs off the column's edge.
- AC-012: A reply table sits on one rounded solid backing between x = 12 and x = 328, long cells wrap onto more lines, and no cell text is cut off or drawn outside the backing.
  - evidence: ui/src/native/thread/column_parts/mod.rs "a_table_fits_the_column_on_one_backing_and_wraps_long_cells"
  - breaker: The last column of a table is clipped at the column's edge, or rows overlap after wrapping.
- AC-013: The message bar is one line and 40 pt tall with round ends, its bottom edge is the column's bottom edge, and it grows by one line height for each typed line up to 5 lines and then scrolls inside, as it does today.
  - evidence: ui/src/native/footer/mode.rs "the_one_line_bar_is_forty_points_tall_and_grows_with_its_lines_up_to_five"
  - breaker: The bar keeps today's 82 pt height, or the second typed line is hidden because the bar no longer grows.
- AC-014: Inside the 340 pt column the microphone and send buttons are 28 pt and sit inside the message bar on its right, typed text never runs under them, the bar and the chips stay between x = 12 and x = 328, and chips too wide for one row show as the single chip with arrows that long lists already use.
  - evidence: ui/src/native/thread/column_parts/mod.rs "the_message_bar_its_buttons_and_the_chips_fit_the_column"
  - breaker: Typed text slides under the send button, or the second chip is clipped at the column's edge.
- AC-015: Thumbs show under the last reply of the thread only, once that reply is finished, on their own small solid backing; no earlier reply shows thumbs, and no thumbs show while a newer turn is still being answered.
  - evidence: ui/src/native/thread/column_parts/mod.rs "thumbs_show_under_the_last_finished_reply_only"
  - breaker: Every finished reply still carries a thumbs row, or the thumbs float with no backing.
- AC-016: The corner capsule rests at 60 percent opacity and is at full opacity while the pointer is anywhere inside the column or while its menu is open; this adds no timer and no tracking area.
  - evidence: ui/src/native/thread/corner_capsule.rs "the_capsule_rests_dimmed_and_is_full_while_the_pointer_is_in_the_column_or_the_menu_is_open"
  - breaker: The capsule stays dimmed while the menu is open, or a new repeating timer is added to watch the pointer.
- AC-017: The corner capsule keeps its 53 x 24 pt size 6 pt from the column's top and right edges, and its menu opens fully inside the 340 pt column with its row not cut off, on a column that is only 120 pt tall too.
  - evidence: ui/src/native/thread/corner_menu.rs "the_capsule_and_its_menu_fit_the_340_point_column"
  - breaker: The capsule is still placed for a 600 pt card and lands outside the column where it cannot be clicked.
- AC-018: Rule cards inside the thread (the edit card and the setup card) are 316 pt wide starting at x = 12, and every label, value and button lies inside the card with no text cut off.
  - evidence: ui/src/native/inline_rules/card_shell/shell_layout.rs "the_card_is_316_wide_and_its_rows_stay_inside_it"
  - breaker: A rule card keeps its 540 pt width and its right half, with the buttons, is off the column.
- AC-019: The rule picker shows its choices in one column 316 pt wide in place of today's two columns of 252 pt, and its search box and every row lie inside the card.
  - evidence: ui/src/native/inline_rules/rule_targets/picker_layout.rs "the_picker_shows_one_column_that_fits_the_316_point_card"
  - breaker: The second picker column is drawn off the edge and its choices cannot be reached.
- AC-020: The usage card is 316 pt wide with its ring placed under its list in place of beside it, the 7 day bars and the limits rows lie inside the card, and its tooltip stays inside the card.
  - evidence: ui/src/native/inline_rules/usage_card/usage_layout.rs "the_usage_card_fits_316_points_with_the_ring_under_the_list"
  - breaker: The ring is still centred at x = 418 and is cut off, or it overlaps the list.
- AC-021: The rules viewer is 316 pt wide with its list on top and the details of the picked rule under it, in place of two panes side by side, and its empty state still shows.
  - evidence: ui/src/native/inline_rules/rules_viewer/viewer_layout.rs "the_viewer_stacks_its_list_over_its_details_at_316_points"
  - breaker: The details pane stays at x = 213 and most of it is outside the column.

### Setting
- AC-022: `threadCorner` is a key in `pill-config.json` that takes exactly `bottom-right` or `bottom-left` and defaults to `bottom-right`; any other value is refused with a message that names the 2 allowed values and writes nothing, and a change is saved with a temp file and rename that keeps every other key, unknown keys included.
  - evidence: cli/src/daily_driver/pill_config.rs "thread_corner_defaults_to_bottom_right_and_only_two_values_are_saved"
  - breaker: A typo such as `top-right` is saved and the column disappears, or saving the corner drops the theme or the mute choice.
- AC-023: A config written before this feature (no `threadCorner` key) loads as `bottom-right` with every other key kept; a missing, empty or corrupt config, or a value typed by hand that is not one of the two, also means `bottom-right`, and reading never overwrites the file.
  - evidence: ui/src/timer_poll.rs "a_config_without_thread_corner_or_a_broken_config_means_bottom_right"
  - breaker: An old config makes the pill fail to start, or a corrupt config is replaced with defaults.
- AC-024: Changing `threadCorner` while the app runs is picked up without a restart: the next column opens in the new corner, and a column that is open moves there.
  - evidence: ui/src/daily_driver/settings_refresh.rs "a_thread_corner_change_is_picked_up_without_a_restart"
  - breaker: The new corner only takes effect after the pill is quit and started again.

### Proof and guardrails
- AC-025: `leko-pill --render-probe` can write the picture it draws as a PNG file, made by a small writer inside the app with no new package, and the file holds exactly the pixels that were drawn, at twice the point size.
  - evidence: ui/src/pill_probes/png_writer.rs "a_written_png_has_the_drawn_size_and_holds_the_same_pixels"
  - breaker: The file does not open as a picture, or its rows are shifted or its colors swapped.
- AC-026: Every code file this feature adds or changes has at most 349 lines, no folder it touches holds more than 8 code files, no em dash or en dash appears in them, `Cargo.lock` gains no package, `ui/Cargo.toml` and `ui/src/native/card_flow.rs` are the same as in the main version, and nothing under `src/blocker-extension/` or the other protected paths is changed.
  - evidence: voice_rs/tests/guardrails.rs "the_corner_column_keeps_every_size_folder_dash_and_protected_path_rule"
  - breaker: A file already near the limit grows past it, a ninth file lands in a full folder, a package is added for the PNG, or `card_flow.rs` is edited.

## Checklist coverage
- UI-1 (no new screen is added; empty: a thread with no bubbles is just the message bar; loading: the thinking pulse with no box; error: the column closes and resets as the card does today) -> criterion:AC-007
- UI-2 (typing, Return, Esc and the hotkey hold work as today; the corner is set with a typed command and needs no pointer; opening the corner menu still needs a pointer, as before) -> criterion:AC-022
- UI-3 (smallest: the shortened column on a small screen and the 120 pt column with its menu; largest: 640 pt with a long thread that scrolls and fades; text wraps and is never cut off) -> criterion:AC-004
- DATA-1 -> criterion:AC-022
- DATA-2 -> criterion:AC-023
- DATA-3 -> criterion:AC-023

## Derived checklist
Not used: this contract has Domains ui and data.

## Edge cases
- The pill is parked in the same corner as the column, or is dragged there while the column is open -> AC-003
- The screen is only 600 pt tall, or the Dock sits on the side the column uses -> AC-004
- Two screens are connected and the pill is on the second one -> AC-004
- A window fills the whole screen behind the column (only the parts sit on it, the gaps stay clear) -> AC-007
- A bright white window is behind the column in the dark theme -> AC-008
- A table has a very long cell, or a bubble holds one long word with no spaces -> AC-012
- Five typed lines in the message bar, then a sixth -> AC-013
- More chips than fit in 316 pt -> AC-014
- A new turn starts while the last reply still shows its thumbs -> AC-015
- `threadCorner` is typed by hand into the file as `top-right` -> AC-023
- The corner is changed while a column is open -> AC-024
- A thumbs note is half written when a new turn starts -> out-of-scope: how a note is kept or dropped is not changed here, only where the thumbs row is drawn
- VoiceOver or another screen reader reads the column -> out-of-scope: the card has no screen reader support today and this contract only changes its place and look

## Out of scope
- Clicks that pass through the gaps between bubbles to the app behind. The whole column rectangle takes clicks and scrolling.
- A tint or blur behind the column, and see-through bubbles. Both sliders of the mock-up stay at their defaults: fully solid parts, no tint.
- A top corner, a free position, dragging the column, or resizing it by hand.
- A menu row or a spoken command to switch the corner. The corner is set in `pill-config.json` with the existing settings command.
- Any change to the pill itself, its anchors, its states or its move mode.
- Any change to what Maeve says, to routing, to the thumbs data that is saved, or to the voice service.
- `tests/ui/pill-web-look/test-pill-states.mjs`, which already expects an old width of 348 and is stale.
- Joining this work or the pointing-words fix into the main version. That needs its own yes.
- Installing the new build over the live app. That happens only after the user has seen the real pictures and said yes.

## Decisions
- The column replaces today's box; the two looks are not kept side by side | keeping both would double the drawing code in 9 files that are within 21 lines of the 349 line limit | REVERSIBLE
- The work builds on `fix/understanding-front-door` (the pointing-words fix), on its own branch `feat/thread-corner-column`, and not on the main version | that fix already changed 10 pill files this work also changes (the usage card and `bubble_layers.rs`), so starting from main would mean redoing or clashing with them | REVERSIBLE
- The branch is made in place in the existing work folder, with no second copy and no second build folder | the disk has 3.8 GB free | REVERSIBLE
- One size source: 340 (column), 12 (side space), 316 (content), 640 (tallest), 16 (screen edge) and 8 (pill gap) are written once in `ui/src/corner_column/` and read everywhere else | today 600 is written in 2 places and 540 in 4, which is how a part ends up laid out for the wrong width | REVERSIBLE
- New pill code goes in two new folders, `ui/src/corner_column/` (sizes and placement, no drawing) and `ui/src/native/thread/column_parts/` (drawn backings), plus `ui/src/pill_probes/png_writer.rs` | `ui/src/native/`, `thread/` and `footer/` already hold 8 code files each, and placement with no drawing code can be tested in milliseconds | REVERSIBLE
- The solid colors are worked out in `palette.rs` from the existing see-through grays and the card fill, not typed in as new numbers | the bubbles then look exactly as today in both themes and follow any later palette change | REVERSIBLE
- The column's whole rectangle takes clicks and scrolling, gaps included | scrolling works anywhere in the column, and per-part hit testing can be added later with no layout change | REVERSIBLE
- With no box, thinking is shown by the pulsing text alone; the outline color change is dropped | there is no outline left to color, and the pill already shows the thinking state | REVERSIBLE
- Thumbs only under the last reply | 4 thumbs rows on their own backings clutter a 340 pt column; the cost is that an earlier reply can no longer be rated once a newer one exists | REVERSIBLE
- The capsule dims to 60 percent from the pointer position the app already polls while a card is open | no tracking area and no new timer, so the resting pill stays as quiet as today | REVERSIBLE
- At 316 pt the picker goes to one column, the usage ring moves under its list, and the viewer stacks its list over its details | each needs 460 to 540 pt today and none fits 316 pt side by side | REVERSIBLE
- `threadCorner` is a camelCase key with dash values, like `muteVoice` and `anchor` | it follows the keys already in `pill-config.json`; none of its words is in the vocabulary lists as banned, and `core/tests/banned_words.rs` is run before the name is used | REVERSIBLE
- The proof for this contract is fast tests with no screen; the 4 on-screen suite files that pin the old place and size are updated in the same change and run once at the end only with the user's yes | on-screen suites take over the screen and are never run unasked | REVERSIBLE
- The PNG writer stores pixels with no compression | about 40 lines, no new package, `Cargo.lock` and the protected `ui/Cargo.toml` stay as they are; the files are larger but are only made for review pictures | REVERSIBLE
- This contract replaces only the place and size rules of the closed contract `pill-thread-and-corner-menu` (centred on the pill, above or below it, 600 pt wide, 560 pt tall); its thread, capsule, menu, hold and limit rules stay in force and its files are not edited | closed contracts stay as they are | REVERSIBLE
