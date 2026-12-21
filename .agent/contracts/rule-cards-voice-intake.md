# Contract: rule-cards-voice-intake

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every placeholder part must be replaced with real text. `/contract open rule-cards-voice-intake` refuses a contract that is not complete.

## Goal

Maeve (voice_rs) sends the structured card payloads and accepts the new pill actions that the Wave 1.5 cards need: a guided setup that stops at a review step, a rules viewer with live on/off toggles, staged edit and delete cards, a 1 to N app or website pick in one turn, outcome replies with one-step Undo chips, a Continue chip after a vocabulary question, and a short settle summary for every card.

## Domains

Domains: data

## Acceptance criteria

- AC-001: Guided setup asks Target, Schedule, Penalty, then Name, and then stops at a review stage instead of saving: the `rule_form` payload carries `stage` (`step` or `review`), the finished steps in the order they were asked and the active step, and the review footer offers the chips Save Rule, Add Seal, Add Pass and Cancel. Save Rule saves once, Cancel saves nothing, and Add Seal or Add Pass saves the rule first and then runs today's seal or pass steps.
  - evidence: `voice_rs/tests/rule_cards/setup_review.rs "setup_stops_at_review_and_saves_only_on_save_rule"`
  - breaker: the rule still saves right after the name answer, or Cancel leaves a saved rule behind.
- AC-002: A `footer_pick` with node `rule_form` and id `jump:FIELD` during an unsaved setup asks only that step again, keeps every other answer, and returns to the review stage once every step is done.
  - evidence: `voice_rs/tests/rule_cards/setup_review.rs "jump_back_reasks_one_step_and_keeps_the_rest"`
  - breaker: jumping back wipes the draft, or a jump on a draft fails because the draft has no rule id yet.
- AC-003: A new pill line `{"action":"footer_targets","node":"pick_app","ids":[...]}` (or node `pick_site`) with 1 to 50 string ids fills every named app or website into the draft in one turn, an id that matches no catalog app is read as a typed name, and the user bubble reads "Use N Apps" or "Use N Websites". An empty list, more than 50 ids, a non-string id, or a node that is not the open one changes nothing.
  - evidence: `voice_rs/tests/rule_cards/target_intake.rs "footer_targets_fills_one_to_fifty_targets_in_one_turn"`
  - breaker: only the first id is kept, or a malformed array is half applied.
- AC-004: The `target_picker` payload lists every catalog app with running apps first (tag `Running`), and for websites the active tab of a frontmost browser (tag `Active tab`), then recent sites from the page log and the common sites, each with an id that stays the same between payloads, plus the ids already chosen.
  - evidence: `voice_rs/tests/rule_cards/target_intake.rs "target_picker_lists_running_apps_first_and_tags_the_active_tab"`
  - breaker: running apps are not listed first, or an id changes between two payloads so a check mark is lost.
- AC-005: Every `rules_table` row carries the name, target, schedule, penalty, seal and pass words, `enabled`, `sealed` and only the actions `allow_edit` allows, plus top-level `on` and `off` counts; a rules.json written by Wave 1 lists unchanged; a toggle reply is marked `in_place: true`, is not spoken, and its rebuilt rows stay gated, while a toggle the seal refuses is a spoken new turn that explains the seal lock.
  - evidence: `voice_rs/tests/rule_cards/viewer_payload.rs "toggle_reply_is_in_place_silent_and_stays_gated"`
  - breaker: a sealed row gets its Delete action back after a toggle, or a toggle starts a new spoken turn.
- AC-006: Edit opens an edit `rule_form` with a `locked` flag on every field the seal blocks from loosening and the choices for each editable field; a pick with id `set:FIELD:CHOICE` stages the change and replies `in_place` with the `staged` count; Save Changes checks `allow_edit` again and writes every staged change in one save with one undo step; Cancel writes nothing.
  - evidence: `voice_rs/tests/rule_cards/staged_edits.rs "staged_changes_save_once_with_one_undo_step"`
  - breaker: each pick saves on its own, or a locked field accepts a loosening change.
- AC-007: Delete sends a `delete_confirm` payload with the rule name, target and schedule and keeps the existing `confirm_delete` yes and no options; outcome replies carry an `icon` (`check`, `trash`, `plus` or `x`) and the text "Updated NAME: ...", "Removed NAME.", "Created NAME: ..." or "Cancelled ...", with the footer chips Undo Edit, Undo Delete or Undo, and Show Rules; one Undo restores the rule exactly, and a deleted rule comes back with its old id at its old place in the list.
  - evidence: `voice_rs/tests/rule_cards/staged_edits.rs "undo_chips_restore_the_last_edit_or_delete_exactly"`
  - breaker: Undo Delete adds the rule back at the end of the list or with a new id.
- AC-008: A "What is TERM?" turn while a setup draft or an edit is open answers with the definition and offers a primary chip "Continue editing NAME" or "Continue rule setup" that reopens the same step or the same edit card with its staged changes; with nothing open, no chip is added.
  - evidence: `voice_rs/tests/rule_cards/resume_chip.rs "term_answer_offers_continue_and_reopens_the_same_card"`
  - breaker: the side question wipes the open step, so Continue reopens nothing.
- AC-009: Every card payload carries `settle` with an `icon` and a `text` ("Showed N rules.", "Showed N apps.", "Showed N websites.", "Opened NAME for editing.", "Asked to confirm deleting NAME."), footer options may carry `primary: true` (Save Rule, Save Changes, Delete NAME, Use N, Continue), and no new voice text holds an em or en dash.
  - evidence: `voice_rs/tests/rule_cards/viewer_payload.rs "every_card_payload_has_a_settle_summary_and_no_dash"`
  - breaker: a card arrives without a summary, so the archived turn has nothing to collapse into.
- AC-010: `spec_version` moves from 2026.12.5 to 2026.12.6 once, in `docs/spec/teacher_policy.toml` and its three test pins, together with the new `dialogue` hash for the changed maeve.toml.
  - evidence: `voice_rs/tests/capability_lock/main.rs "the_policy_file_hashes_match_the_code_the_terms_the_ladder_and_the_dialogue"`
  - breaker: maeve.toml gains chips or keys while the stored `dialogue` hash still holds the old value.
- AC-011: `voice_rs/src/main.rs` stays exactly 348 lines, `replies.rs` stays under 350, `voice_rs/tests/dialogue_spec/word_checks.rs` is not edited, Cargo.lock and the protected paths are unchanged, and every new file has at most 349 lines in a folder of at most 8 files.
  - evidence: `voice_rs/tests/capability_lock/main.rs "the_spec_lock_keeps_layout_caps_the_lock_file_and_protected_files_unchanged"`
  - breaker: a new file lands in a folder already at 8 files, or `main.rs` gains a line.

## Checklist coverage

- DATA-1 -> criterion:AC-006
- DATA-2 -> out-of-scope: a missing or corrupt rules.json is reported by the existing core store from Wave 1, and this contract adds no new data file
- DATA-3 -> criterion:AC-005

## Edge cases

- `footer_targets` with an empty list, 51 ids or a number inside the array changes nothing and keeps the question open -> criterion:AC-003
- Two catalog apps with the same display name in different folders keep two different ids, so both can be checked -> criterion:AC-004
- A seal starts between staging and Save Changes: the save refuses, names the blocked field and writes nothing -> criterion:AC-006
- The 50 second question expiry drops the draft before Continue is picked: Continue says the setup timed out and opens nothing -> criterion:AC-008
- Undo after a newer change replaced the one undo slot undoes only that newest change -> criterion:AC-007
- A list of every open browser tab -> out-of-scope: no tab source exists and the browser extension is a protected path

## Out of scope

- Drawing any card in the pill (contract `rule-cards-native-drawing`) and term clicks or turn settling in the pill (contract `term-clicks-thread-settle`).
- A list of every open browser tab and the `Open tab` tag.
- An undo history longer than one step.
- Rewording any key listed in `voice_rs/tests/dialogue_spec/fixtures/old_sentences.tsv`.

## Decisions

- Add a `footer_targets` line with an `ids` array, parsed in `conversation/footer/line.rs` | ids are exact while comma-joined text can split app names, and `is_footer_line` already matches it so `main.rs` stays at 348 lines | REVERSIBLE
- Keep the voice ask order Target, Schedule, Penalty, Name, then add a Review stage | the guided flow stays data-driven in maeve.toml and the rail shows steps in the order they were asked | REVERSIBLE
- Add Seal and Add Pass at review save the rule first, then run today's seal and pass steps | seal and pass need a saved rule id today | REVERSIBLE
- Keep the one-slot undo with no undo token | composer chips only live in the newest footer, so a chip cannot outlive the change it undoes | REVERSIBLE
- Toggles and staged edits reply `in_place` and silent | the viewer and edit card stay open without a new turn or speech | REVERSIBLE
- Put new code only in `voice_rs/src/dialog/rule_form/` (review_step, draft_jump, target_ids, card_payloads) and `voice_rs/src/dialog/rule_edit/` (staged_edits, undo_chips, resume_chip) | both folders are on the word_checks allow-list, end at 7 and 6 files, and share the word rule with this slug | REVERSIBLE
- New wording goes in new maeve.toml keys only, with a colon instead of a dash | rewording an old_sentences key needs an APPROVED entry in `word_checks.rs`, which is at its 349-line cap, and dashes are banned | REVERSIBLE
