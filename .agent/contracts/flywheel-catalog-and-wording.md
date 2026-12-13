# Contract: flywheel-catalog-and-wording

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
The app list holds only real apps and saves without errors. The Teacher learns only from full context (the user's note, earlier turns and the open question) and never puts an entry live on its own. Turn ids stay unique across restarts. Maeve's term, rule-list, capability and "What is X?" answers read cleanly. Covers audit Bugs 4, 6, 7, 8, 9 and 10 (`/tmp/teacher-flywheel-live-audit.md`).

## Domains
Domains: data
Verify-Timeout: 3600

## Acceptance criteria
- AC-001: A bundle whose `Info.plist` has `LSUIElement` or `LSBackgroundOnly` set to true (as a plist boolean true, `1` or `YES`) never enters the app catalog, whether it is found by the folder scan or by the running-process list.
  - evidence: voice_rs/tests/app_catalog/background_filter.rs "agent and background-only bundles never enter the catalog"
  - breaker: `plist_string` reads only string values, so a boolean true is missed and helper agents stay in the list.
- AC-002: A `.app` nested inside another `.app/Contents/`, and any running path under `/System/Library/CoreServices`, `/System/Library/PrivateFrameworks`, `/Library/Apple` or a `Frameworks` folder, is never adopted as an app; with a fixture of 3 real apps, 4 helper bundles and a `ps` list of 6 paths, the catalog holds exactly the 3 real apps and no "Ability Services".
  - evidence: voice_rs/tests/app_catalog/background_filter.rs "helpers and system service paths are never adopted as running apps"
  - breaker: `PsRunning` keeps any `ps` line up to `.app/`, so 39 helper agents reach the 122-option list.
- AC-003: Catalog saves never collide: 8 threads that refresh and save at the same moment produce 0 "was not saved" errors, the final `app-catalog.json` parses, and no `.tmp` file is left; each save uses its own temp name, and a background refresh that is already running is not started twice.
  - evidence: voice_rs/tests/app_catalog/save_race.rs "eight overlapping saves all land with no error and no temp file left"
  - breaker: every save writes the one fixed `app-catalog.json.tmp`, so the second rename fails with "No such file or directory".
- AC-004: When a second `reply_ratings.jsonl` row for an already-taken turn id carries a non-empty `note`, the note reaches the Teacher: if that turn's queue row has not been graded, its `note` is filled in; if it was graded, one new `rated_note` row with the note is queued; a repeat row with no note still does nothing.
  - evidence: voice_rs/tests/flywheel/rating_notes.rs "a note row for a seen turn reaches the queue"
  - breaker: `rated_seen` skips the noted row, so the user's explanation never reaches the grader (all 7 notes in the audit were lost).
- AC-005: Each queue row, and the grader prompt built from it, holds the user's note, the rating's `earlier` turns (query and reply) and the question that was open on that turn (`waiting_question`, or none).
  - evidence: voice_rs/tests/flywheel/rating_notes.rs "the grader prompt holds the note the earlier turns and the open question"
  - breaker: the grader sees "An app." alone and learns to abstain, without knowing it answered "What target should I use?".
- AC-006: The grader can answer `skip` (a UI bug, a multi-turn state bug or a wording note, not a phrase to learn); a `skip` writes one flywheel row with its reason and no playbook entry.
  - evidence: voice_rs/tests/flywheel/grader_tests.rs "a skip verdict writes no playbook entry"
  - breaker: every thumbs-down becomes a learned entry, including complaints about buttons.
- AC-007: An entry the grader makes from a thumbs-down on a reply that did not come from the playbook is saved as `pending`, not priority and never `abstain`, and a `pending` entry never answers a turn; only the existing promotion path can make it live.
  - evidence: voice_rs/tests/flywheel/grader_tests.rs "a graded thumbs down is saved pending and never answers"
  - breaker: `grader.rs` writes `Status::Live` with priority, so a guess made without context hijacks a local turn at once.
- AC-008: A thumbs-down on a reply that came from a learned entry still marks that entry `rejected` at once and queues it to be graded again.
  - evidence: voice_rs/tests/flywheel/rating_tests.rs "a thumbs down on a learned reply still rejects it at once"
  - breaker: the move to `pending` also slows down rejection, so a bad live entry keeps answering until the grader runs.
- AC-009: Turn ids never repeat across voice restarts: on start the worker continues from 1 past the highest turn id in `decision_log.jsonl` and in `teacher_counter.json`'s `rated_seen` (a log ending at 25 makes the next turn 26), and with both files missing it starts at 1.
  - evidence: voice_rs/tests/playbook/turn_ids.rs "turn ids keep counting across a restart"
  - breaker: `REPLY_TURN` starts at 0 in every process, so after a restart a thumbs-down on the new turn 1 is skipped or joined to the old turn 1.
- AC-010: Every decision log row holds `reply` (the text Maeve said, or empty when she said nothing) and `waiting_question` (the open node id, or null).
  - evidence: voice_rs/tests/playbook/turn_ids.rs "each decision row holds the reply and the open question"
  - breaker: the log keeps only the utterance, so an audit cannot see what Maeve answered on unrated turns.
- AC-011: "What is a rule / target / schedule / penalty / pass / seal?" each get only the term's definition: no "Your", no rule name and no target name, whatever rules exist; the `terms.example_*` keys are gone from `maeve.toml`.
  - evidence: voice_rs/tests/term_help/clean_definitions.rs "every term answer is the plain definition with no rule example"
  - breaker: `explain()` still adds `example()`, giving "Your the Vivaldi app rule uses this."
- AC-012: A new rule is named after its target: apps by the app name ("Vivaldi"), sites by the site ("YouTube"), never starting with "Block " and never "the … app"; this covers `seal_gate::create` and every `apply_rule` path.
  - evidence: voice_rs/tests/setup_dialogue/rule_names.rs "a new rule is named by its target"
  - breaker: `seal_gate/mod.rs:142` keeps `format!("Block {site}")`.
- AC-013: The rule list reads cleanly, even for old names: a leading "Block " and a "the X app" wrapper are removed from the shown name, and each item reads "{name} — blocks {target}, {state}"; with the live `rules.json` fixture the list is "Vivaldi — blocks the application Vivaldi, not sealed; Anki — blocks the application Anki, not sealed; Anki (2) — blocks the application Anki, not sealed".
  - evidence: voice_rs/tests/setup_dialogue/rule_names.rs "the rule list strips old names and reads cleanly"
  - breaker: `status.list_item` still prints "Block the Vivaldi app blocks the Vivaldi app, not sealed".
- AC-014: The answer to "Can I block an app?" and other capability questions never says "policy pack", "seal a block" or a rule name, and ends without an example taken from the user's rules.
  - evidence: voice_rs/tests/dialogue_spec/word_checks.rs "the capability answer uses only canonical words and no rule example"
  - breaker: `general.capability_actions` keeps "a policy pack for a set time, seal a block", and the reply still ends "such as Block the Vivaldi app."
- AC-015: "What is X?" and "What does X do?" open the terms menu only when X is missing or asks for the list ("What terms can you explain?"); when X is an installed app in the catalog (for example "FluidVoice") the reply says it is an app on this Mac, whether it is running, whether a rule covers it, that Leko does not know what apps do, and how to make a rule for it; any other X passes on to the router and the Teacher.
  - evidence: voice_rs/tests/term_help/unknown_word.rs "what is an app gives its local status and an unknown word never gets the menu"
  - breaker: `asked()` falls through to the menu for any "what is", so "What is FluidVoice?" gets "I can explain rule, target… Which one?" twice.
- AC-016: After the `maeve.toml` and policy changes, the spec lock is green: `docs/spec/teacher_policy.toml` holds the new part hashes and a new `spec_version`, and learned entries saved under the old `spec_version` are marked stale by the existing check.
  - evidence: voice_rs/tests/capability_lock/main.rs "the policy file hashes match the code the terms the ladder and the dialogue"
  - breaker: the dialogue changes but the hash is not updated, so the lock test fails or old entries keep answering against new wording.

## Checklist coverage
- DATA-1 -> criterion:AC-003
- DATA-2 -> criterion:AC-009
- DATA-3 -> criterion:AC-013

## Edge cases
- An `Info.plist` that is missing, empty or broken: the bundle is kept and named by its file, as today -> AC-001
- An app the user dragged into `/Applications` that lives inside another app's folder as a real, visible app -> AC-002
- The catalog folder is not writable: one log line and the old file is left as it was -> AC-003
- A note row arrives before the plain row for the same turn -> AC-004
- A rating row with no `earlier` field (older pill) still queues, with empty context -> AC-005
- The grader returns an unknown kind: it is treated as `skip` and logged -> AC-006
- `decision_log.jsonl` is missing or its last line is half-written -> AC-009
- Two rules whose clean names are the same (rule-3 "Block the Anki app" and rule-4 "Anki") -> AC-013
- "What is Vivaldi?" for an app that already has a rule -> AC-015
- "What is a pass?" asked with no rules at all -> AC-011

## Out of scope
- Removing the 5 bad `teacher.*` entries from the live `learned_playbook.toml`; done by hand after the merge (decision D8).
- Renaming the rules stored in the live `rules.json`; old names are only cleaned up when shown.
- A way to promote `pending` entries to live; this contract adds none.
- A rules graph or table; a later feature.

## Decisions
- D1: An app is filtered out by `LSUIElement` / `LSBackgroundOnly`, by being nested inside another app, or by a system service path | the request's 3 rules; together they remove all 39 helpers seen in the live catalog | REVERSIBLE
- D2: Temp names are `app-catalog.json.PID.COUNTER.tmp`, and one in-flight flag stops a second background refresh | unique names fix the rename race and the flag stops wasted rescans | REVERSIBLE
- D3: A note that arrives after grading queues a new `rated_note` row; it does not rewrite rows already graded | the queue stays append-only for graded rows | REVERSIBLE
- D4: Grader entries from a thumbs-down on a non-playbook reply are saved `pending`, and nothing promotes them yet | the request; the user reviews pending entries before any go live | REVERSIBLE
- D5: Turn ids continue from the highest id in the decision log and `rated_seen`, with no new file | no new state file, and both files are already read at start | REVERSIBLE
- D6: An app target is said "the application {app}" (`rules.phrase_app`), and two rules with the same shown name get " (2)", " (3)" | the turn 1 note asked for a more formal "the application named Vivaldi"; numbering keeps old duplicate names apart | REVERSIBLE
- D7: The new capability line is "I can block apps, websites or the whole device for a set time or on a schedule, seal a rule so it can't be turned off early, and check or list your rules." | uses only canonical terms (target kinds, seal, rule) and no example | REVERSIBLE
- D8: After the merge to `main`, by hand: back up the live `learned_playbook.toml`, then remove the 5 `teacher.*` entries (`66e93a7c`, `381c6126`, `96828c76`, `15aa36d8`, `44bb7629`) and keep every `seed.*` entry; refresh `maeve-dialogue.toml`; delete `app-catalog.json` so it is rebuilt with the filter | these entries were made without context and would keep answering | REVERSIBLE
- D9: One new code file, `voice_rs/src/teacher/flywheel/rating_notes.rs` (folder 8 of 8 with `mod.rs`; this contract's name shares "flywheel" with the folder). The bundle filter goes into the existing `voice_rs/src/app_catalog/bundle_names.rs` (30 lines, already reads `Info.plist`) and `scan.rs` (82), because `app_catalog/` is already 8 of 8 with `mod.rs`. The app answer for "What is X?" goes into the existing `voice_rs/src/dialog/term_help/explain.rs` (166 lines, about 60 freed when `example()` goes), because a new file in `term_help/` fails the plan gate's folder rule and the `dialogue_spec` new-code folder list. `replies.rs` (341) and `main.rs` (348) get 0 new lines | the 350-line cap and the plan gate | REVERSIBLE
