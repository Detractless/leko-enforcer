# Contract: rule-form-and-table

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open rule-form-and-table` refuses a contract that is not complete.

## Goal

Draw two inline monochrome views inside the expanded native Pill thread — a live-updating two-column Rule Form and an Inline Rules Table — that match the exact geometry, palette, typography and CALayer hit-test architecture of `ui/src/native/**`, driven by the structured `rule_form` and `rules_table` payloads from contract `v1-guided-rule-editing`.

## Domains

Domains: ui

## Acceptance criteria

- AC-001: A `rule_form` reply renders a 540 px wide view directly below the reply bubble with a 10 px top margin, 12 px 14 px padding, 12 px corner radius, `p.bot_bubble` fill, 1 px `p.bot_border` stroke, and no "New Rule" / "Edit Rule" header and no `#005` tag at the top.
  - evidence: `tests/ui/native/rule-form.test.mjs "the_form_has_no_header_and_starts_at_the_grid"`
  - breaker: a header bar or tag shifts the grid down and breaks the locked padding.
- AC-002: The form is a 2-column × 3-row grid with 14 px column gap and 10 px row gap, in order Row 1 `Rule Name | Target`, Row 2 `Schedule | Penalty`, Row 3 `Seal | Pass`.
  - evidence: `tests/ui/native/rule-form.test.mjs "the_grid_has_two_columns_and_three_rows_in_order"`
  - breaker: a field moves out of its locked cell or the gaps differ.
- AC-003: Each field shows an 11 pt label (`p.ink` on the active step, `p.muted` otherwise) above a 30 px tall, 8 px radius recessed read-only box (`#151515` dark / `#FAFAFA` light) with 12 pt text; every unchosen field shows `Pending` in muted ink at 0.62 opacity, and the active step or hover draws `p.listen_border`.
  - evidence: `tests/ui/native/rule-form.test.mjs "unchosen_fields_show_pending_and_active_field_uses_listen_border"`
  - breaker: a suggested default appears in an unchosen box, or the active step has no visual highlight.
- AC-004: Hovering any field box shows the existing native `NSPanel` tooltip from `term_hints/tooltip.rs` with expanded detail, and clicking a box emits a field-jump action that updates that field in place in the composer without scrolling back up.
  - evidence: `tests/ui/native/rule-form.test.mjs "field_hover_shows_tooltip_and_click_jumps_field"`
  - breaker: a second tooltip panel is created, or a click does not reach the composer.
- AC-005: `rules_table` renders a 540 px wide table with 10.5 pt weight 0.4 uppercase headers, 11.5 pt cells, a right-aligned 11.5 pt monospaced `STATE` column and 1 px `p.border` row dividers; columns are `RULE` (`#001 YouTube`), `TARGET`, `SCHEDULE`, `MODIFIER`, `STATE` (`On` / `Off` / `Sealed`).
  - evidence: `tests/ui/native/rules-table.test.mjs "the_table_matches_native_typography_and_columns"`
  - breaker: `STATE` is proportional instead of monospaced, or separators are missing.
- AC-006: Hovering a row shows full rule detail in the same native tooltip; clicking a row highlights it and loads the four live composer chips Edit, Rename…, Turn On/Off and Delete, gated by `core::allow_edit`.
  - evidence: `tests/ui/native/rules-table.test.mjs "row_click_highlights_and_loads_gated_chips"`
  - breaker: a denied action is offered as an enabled chip, or hover opens a second window.
- AC-007: All drawing uses Core Animation layers and pure rect hit tests on the existing click-through `NSPanel`, with zero window shadows, R=G=B Gray palette in dark and light themes, the live 130 px composer footer, and zero new lines in `ui/src/native/card_flow.rs`, `voice_rs/src/main.rs` and `voice_rs/src/replies.rs`.
  - evidence: `tests/ui/native/rules-layout.test.mjs "monochrome_layers_and_near_cap_files_untouched"`
  - breaker: a window shadow appears, a near-cap file grows, or a colored pixel is drawn.
- AC-008: Every new drawing file lives in `ui/src/native/inline_rules/`, a new feature subfolder that shares a word with this contract slug, with at most 8 code files per folder and at most 350 lines per file.
  - evidence: `tests/ui/native/rules-layout.test.mjs "inline_rules_folder_stays_within_file_and_folder_caps"`
  - breaker: a new file is added directly to `native/`, `footer/` or `robot_art/`, all already at 8 of 8.

## Checklist coverage

- UI-1: unchosen fields and an empty rules table have a visible empty state, payload arrival is the loading state, and a malformed payload clears the view -> criterion:AC-003
- UI-2: field and row actions are reachable by clicking the boxes and the composer chips without a mouse-only control -> criterion:AC-004
- UI-3: text is truncated with an ellipsis and nothing is cut off at the 600 px card width -> criterion:AC-005

## Edge cases

- A `rule_form` payload with no fields clears the inline view instead of drawing an empty box -> criterion:AC-003
- A `rules_table` with more rows than fit scrolls with the existing glide scroll and keeps the STATE column aligned -> criterion:AC-005
- A malformed payload is ignored and the previous reply text still renders -> out-of-scope: payload schema validation is owned by contract `v1-guided-rule-editing`
- Dark and light palettes both keep `Pending` in muted ink and the active field in `listen_border` -> criterion:AC-003
- A row action whose `allow_edit` check fails loads no chip -> criterion:AC-006

## Out of scope

- Building the `rule_form` and `rules_table` payloads and handling the returned actions in `voice_rs` (contract `v1-guided-rule-editing`).
- Core penalty enum, migration and spoken strings (contract `v1-core-penalty-and-migration`).
- Usage tracking and charts, browser extension quick-add popup, reusable `*` Exceptions, App Window Titles, `All Users` scope, and new Seal/Pass unlock UIs.

## Decisions

- Put all new drawing in `ui/src/native/inline_rules/` | `native/`, `footer/` and `robot_art/` are at 8 of 8 files and the folder name shares `rule` with this slug | IRREVERSIBLE
- Reuse `term_hints/tooltip.rs` for field and row detail | the pill already owns one lazily created native tooltip and no other panel is needed | IRREVERSIBLE
- Keep each new file under 300 lines across six files | verified against the real folder-check and linecap rule code before drafting | REVERSIBLE
- No header bar and no `#005` tag | locked by the user so the grid padding stays clean and tight | IRREVERSIBLE
