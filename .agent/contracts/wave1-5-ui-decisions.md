# Wave 1.5: one-page decision summary (2026-12-14)

Read-only probe done. Three drafts written and checked with the real contract validator (0 problems each). Queue `wave15-rule-cards` is created but NOT opened. 0 `src/` edits, 0 builds. Base: `main` at `39d79f3`.

## Queue split (build order, one queue, free-disk floor 5,000 MB)

1. `rule-cards-voice-intake` (data): Maeve sends the card payloads and takes the new actions. Review step, jump back, `footer_targets`, picker list, gated toggles, staged edits, delete confirm, outcome icons with Undo chips, Continue chip, settle summaries, `spec_version` 2026.12.6.
2. `rule-cards-native-drawing` (ui): unified card shell, Setup E rail, Viewer E2, Edit and Delete cards, Picker A2, inline search, wheel scrolling inside lists, primary chips. Retires the Wave 1 form and table.
3. `term-clicks-thread-settle` (ui): clickable terms with no popup, a live turn shows only its card, archive collapses it into an icon bubble, outcome icons.

## Decisions only you can make (one recommended answer each)

1. **Build voice first, then drawing, then terms and settle?** Recommended: yes. Every card draws from a payload, so the payload shape is locked before any drawing code.
2. **Inline search reuses the one composer text field in a "search mode", with its text mirrored into the 30 px box and a drawn caret?** Recommended: yes. One focus owner; a second AppKit field would have to follow scrolling and the fade mask, and the layout guard bans AppKit views in `inline_rules`.
3. **The picker sends one new `footer_targets` line with an `ids` array?** Recommended: yes. Ids are exact, and `main.rs` stays at 348 lines because `is_footer_line` already matches it.
4. **Websites list = active tab, recent sites, common sites and typed entries, with no "Open tab" tag?** Recommended: yes. No open-tab source exists, and the browser extension is a protected path.
5. **Voice keeps asking Target, Schedule, Penalty, Name, then stops at a new Review step (Save Rule, Add Seal, Add Pass, Cancel)?** Recommended: yes. Add Seal and Add Pass save the rule first, because seals and passes need a saved rule id today.
6. **The Edit card stages changes and saves once on Save Changes (one undo step), checking `allow_edit` again at save?** Recommended: yes.
7. **Toggles and staged picks update the card in place, silently; a toggle the seal refuses is a spoken new turn?** Recommended: yes.
8. **Keep the one-slot undo; Undo Delete brings the rule back with its old id at its old place?** Recommended: yes. Chips live only in the newest footer, so no undo token is needed.
9. **Outcome and summary texts use a colon instead of your em dash ("Updated NAME: set ...")?** Recommended: yes. `word_checks.rs` bans dashes in voice text and is at its 349-line cap.
10. **Hover shows the tint and a hand cursor only, with no trailing "?", and `term_hints/tooltip.rs` is deleted?** Recommended: yes. A "?" glyph would move words, and the bubble size must not change.
11. **One `spec_version` bump, 2026.12.5 to 2026.12.6, in contract 1 only?** Recommended: yes. maeve.toml only changes there.
12. **Retire the Wave 1 form and table files and the `rule-form` / `rules-table` window tests, and move the `rules-layout` guard baseline from `c34c0c1` to `39d79f3`?** Recommended: yes. The views are replaced, and git keeps the old files.
13. **Footer options get an optional `"primary": true` flag, drawn as a filled ink chip?** Recommended: yes. It is the smallest change to the footer payload.

## Findings from the probe

- **Pre-existing red (read from `git diff`, not run):** `rules-layout.test.mjs` "monochrome_layers_and_near_cap_files_untouched" likely fails on main today, because the bugfix pass changed `voice_rs/src/main.rs` and `replies.rs` after `c34c0c1` (21 lines in, 20 out). Decision 12 fixes it in contract 2.
- **Esc with the composer focused:** it blurs the field today; whether it also closes the card is a guess until a run-time check in contract 2. The hand cursor on the non-activating panel is also unverified until contract 3.
- **Already there:** core stores many targets per rule (`SpecificApps{apps}`, `SpecificWebsites{sites}`), and voice already answers "what is X" (`explain.rs`). No toggle, checkbox, trash, lock or apps icon exists yet.
- **Gaps contract 1 closes:** no Save Rule or Cancel chip, a table toggle records no undo and rebuilds rows ungated, a side question drops the open step, and no "Showed N rules" text exists anywhere.

## Verified new-file paths (real gate code: naming, R5 feature folder, folder cap; 0 problems)

- C1 (13): `voice_rs/src/dialog/rule_form/{review_step,draft_jump,target_ids,card_payloads}.rs` (3 to 7 files), `voice_rs/src/dialog/rule_edit/{staged_edits,undo_chips,resume_chip}.rs` (3 to 6), tests `voice_rs/tests/rule_cards/{main,setup_review,target_intake,viewer_payload,staged_edits,resume_chip}.rs`.
- C2 (22): under `ui/src/native/inline_rules/`: `card_shell/{mod,shell_layout,shell_layers,inner_scroll,search_box,card_icons}.rs`, `rule_setup/{mod,setup_layout,setup_layers}.rs`, `rules_viewer/{mod,viewer_layout,viewer_layers,toggle_switch}.rs`, `edit_cards/{mod,edit_layout,edit_layers,delete_card}.rs`, `rule_targets/{mod,picker_layout,picker_layers}.rs`; tests `tests/ui/native/{rule-cards,target-picker}.test.mjs`. Deletes 4 Wave 1 files (`inline_rules/` 8 to 4) and 2 tests.
- C3 (4): `ui/src/native/term_hints/term_click.rs` (stays at 4 once `tooltip.rs` goes), `ui/src/native/thread/settle_bubble.rs` (7 to 8), tests `tests/ui/native/{term-clicks,thread-settle}.test.mjs` (`tests/ui/native/` ends at 6).

## Hard caps untouched

`ui/src/native/card_flow.rs` 349, `voice_rs/src/main.rs` 348, `replies.rs` under 350, `word_checks.rs` 349 (not edited), Cargo.lock. The full folders `ui/src/native/`, `footer/`, `voice_rs/src/`, `dialog/actions/`, `voice_rs/tests/` and `dialogue_spec/` (8 of 8 each) get no new direct files. Edits near the cap (`footer/mode.rs` 340, `footer/layout.rs` 335, `app.rs` 333, `controller.rs` 332, `card_layers.rs` 321, `turn_steps.rs` 343) go through `#[path]` child modules or the new files; a file that would pass 349 lines is split, never grown.

## Helper hygiene for the build agents

- One fresh helper per contract. Source changes only through the file editor; never `sed -i`, `perl -i` or shell redirection.
- `cargo test --offline --locked`, isolated `CARGO_TARGET_DIR`, `CARGO_BUILD_JOBS=2`; export `LEKO_GLIDE_MSI_DIR` before any glide-loading test; window tests run once, in the foreground, at the end.
- Free SSD at or above 5,000 MB; live app and LaunchAgents untouched until the queue is merged; `.agent/*` and `.claude/locks.json` stay unstaged.

## Out of scope for Wave 1.5

Open-tab list and the "Open tab" tag, undo longer than one step, rewording existing `old_sentences` keys, reopening an archived card from its summary bubble, a trailing "?" on terms, the legacy `ui/src/card.rs` parser.
