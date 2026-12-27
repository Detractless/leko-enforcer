# Contract: green-tests-then-clean

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
The project's tests pass again, so a clean-up can be checked, and then the 195 findings of the 2026-12-27 scan are cleaned in one go.
The user approves once: nothing in this work stops to ask about a single test or a single finding.

## Domains
Domains: none
Verify-Timeout: 3600

## Acceptance criteria

### Part 1: the tests pass

- AC-001: The project has one named check, and it never runs an on-screen pill test file.
  - evidence: tests/project-check/named-check.test.mjs "the named check runs no on-screen test file"
  - breaker: The check starts a file under tests/ui/native and opens windows on the user's screen.
- AC-002: No test file calls the Python voice program that was removed on 2026-12-02.
  - evidence: tests/project-check/named-check.test.mjs "no test file calls the removed Python voice program"
  - breaker: A dead test stays and fails with "No module named 'voice'".
- AC-003: Every collector test loads code that exists, and the collector tests pass.
  - evidence: tests/project-check/named-check.test.mjs "every collector test loads code that exists"
  - breaker: A collector test loads from tests/src, a folder that does not exist, so the whole file fails.
- AC-004: The old pill tests find the test build by themselves and pass in a work copy that has no finished release build.
  - evidence: tests/project-check/named-check.test.mjs "the old pill tests run against the test build"
  - breaker: The tests look only in target/release, so 54 of them fail in a work copy.
- AC-005: A guard of a finished contract no longer fails only because its files are not part of today's change, and its size, folder, dash and protected path rules still run.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "the_model_strip_keeps_every_size_folder_dash_and_protected_path_rule"
  - breaker: The guard still demands that its files were changed today, or it passes without checking any rule.
- AC-006: No spoken sentence is written in Rust code.
  - evidence: voice_rs/tests/dialogue_spec/guardrail.rs "no_spoken_reply_is_hardcoded_in_voice_rs_src"
  - breaker: The sentence in model_choice/model_list.rs stays in the code and not in the dialogue file.
- AC-007: The policy file's hashes match the code, the terms, the ladder and the dialogue.
  - evidence: voice_rs/tests/capability_lock/main.rs "the_policy_file_hashes_match_the_code_the_terms_the_ladder_and_the_dialogue"
  - breaker: The dialogue or the ladder changed and the policy file still holds the old hash.
- AC-008: The speech model file test passes under the named check and changes no installed model file.
  - evidence: voice_rs/tests/kroko_harvest/main.rs "a_missing_or_broken_krokom_file_gives_a_plain_error_and_writes_nothing"
  - breaker: The test stops with "set LEKO_KROKO_MODEL_DIR" on a Mac where that setting is absent.
- AC-009: Every test that a finished bar contract names still exists.
  - evidence: voice_rs/tests/model_bar_guard/main.rs "every_test_named_by_the_finished_bar_contracts_still_exists"
  - breaker: A named test was renamed or removed and the list was not kept true.
- AC-010: An older model list file loads unchanged.
  - evidence: voice_rs/tests/added_models/list_tests.rs "older_files_load_unchanged"
  - breaker: The expected list is stale, so a real change in loading goes unseen.
- AC-011: The vocabulary names the pill at rest and says that exit shuts the bar back to the pill.
  - evidence: voice_rs/tests/model_bar_guard/pill_rules.rs "the_vocabulary_says_exit_shuts_the_bar_back_to_the_pill"
  - breaker: The term is missing from the vocabulary file.
- AC-012: The named check covers every off-screen Node test and the Rust tests of every program in the project, and it ends with 0 failures.
  - evidence: tests/project-check/named-check.test.mjs "the named check covers the Node tests and the whole Rust test run"
  - breaker: The check leaves one program out, so a clean-up can break it unseen.

### Part 2: the clean-up

- AC-013: The scan leaves out every protected path and gives the reason for each.
  - evidence: tests/project-check/named-check.test.mjs "the scan leaves every protected path out with a reason"
  - breaker: A finding in a protected path is offered as a fix and a protected file gets edited.
- AC-014: Every one of the 195 findings is marked fixed, or left with a plain reason.
  - evidence: tests/project-check/clean-results.test.mjs "every one of the 195 findings is marked fixed or left with a reason"
  - breaker: A finding drops out of the count with no fix and no reason.
- AC-015: The results page lists every file the clean-up changed, and none of them is a protected path.
  - evidence: tests/project-check/clean-results.test.mjs "no changed file on the results page is a protected path"
  - breaker: A protected file is changed and the results page does not show it.
- AC-016: After the clean-up the layout rules hold: at most 349 lines per code file and 8 code files per folder.
  - evidence: tests/project-check/named-check.test.mjs "the layout check passes"
  - breaker: A shared function is put into a file that then goes over the line cap, or into a full folder.
- AC-017: The scan after the clean-up has no finding that the scan before did not have, apart from names that only lost their last user.
  - evidence: tests/project-check/clean-results.test.mjs "the results page shows 0 new findings after the clean-up"
  - breaker: A fix for one duplicate makes a new duplicate or a new long function.

## Checklist coverage

## Derived checklist
- D-1: The check that guards the clean-up must itself be green before the first edit -> criterion:AC-012
- D-2: The check must not open windows or use the mic, the Keychain or live data -> criterion:AC-001
- D-3: A test for a thing that no longer exists is removed, not left to fail -> criterion:AC-002
- D-4: A guard must check a rule that is true on any day, not compare today with one past day -> criterion:AC-005
- D-5: A protected path is never edited, also not by a clean-up -> criterion:AC-013
- D-6: Every finding has an end state a person can read -> criterion:AC-014
- D-7: A clean-up must not trade one finding for another -> criterion:AC-017
- D-8: The layout caps still hold after code is moved -> criterion:AC-016

## Edge cases
- A finding sits in a protected path (24 of the 195 do): it is marked left: protected -> AC-013
- A duplicate spans two programs and its shared home would need an edit to a protected file such as ui/Cargo.toml: it is marked left with that reason -> AC-014
- A clean-up batch breaks a test: the batch is undone, tried at most twice, then marked left: broke tests -> AC-014
- A finding is only a hint (114 are marked "check") and the two places do not do the same job: it is marked left: not the same job -> AC-014
- A dead test file is named as evidence by a finished contract: the file is still removed and the results page names the contract and the test -> AC-014
- A dead test file is named by a contract that is still open -> out-of-scope: the file is kept, kept out of the named check, and listed on the results page
- A Rust test outside the 23 known ones fails in a program not measured yet (ui, cli, daemon, glide): it is fixed by the same rule as the others -> AC-012
- A test needs the mic, the screen, the Keychain or the live data folder -> out-of-scope: it stays out of the named check and is listed
- Another chat changes a file between two batches: the batch is redone on the new state and nothing of theirs is overwritten -> AC-014
- The disk runs low during the long test runs -> out-of-scope: work stops and the user is told; only target/ladder/debug may be removed, as already approved

## Out of scope
- The 25 on-screen pill test files: not run, not changed, and their three known failures stay.
- Any change to what the app says, shows or saves. This is a clean-up, not a feature.
- Renaming any existing test.
- Installing the 7 scan helper tools that were not found.
- The user's saved rules, live data, model files, service files and browser settings.
- The open contracts of other chats and their state files.
- The Python files under tests/python: listed on the results page if dead, not removed here.

## Decisions
- These 16 test files are removed: in tests/voice barge_in_and_cancel, instance_echo, preroll_buffer, push-to-talk-flow, serialized_turns, speech_cadence, speech_verbalizer, zero_model_turn; in tests/audio audio-echo-bridge, rnnoise-onset, silero-onset, ten-onset, webrtc-onset; tests/collector/clean_summaries; and tests/python-runner.mjs and tests/voice-script-fixtures.mjs | they test the Python voice program and the Swift pill, both gone; the project history keeps them | REVERSIBLE
- A stale guard is fixed, never removed: it keeps its name and its layout rules, and stops asking that its files are part of today's change | finished contracts name these tests as their evidence | REVERSIBLE
- Any other failing test is fixed; it is removed only when the thing it tests no longer exists, and the results page names it with the reason | a red test hides the next real break | REVERSIBLE
- Opening this contract is the yes for every kind of fix the clean-up would ask about one by one: duplicates, long functions, comments, colors and sizes, inline style | the user asked for no back and forth | REVERSIBLE
- The 114 "check" hints are judged by the agent: fixed when both places clearly do the same job, else left with a reason | they are hints, and a wrong merge is worse than a duplicate | REVERSIBLE
- The named check is the test script in a new package.json; it builds into target/ladder and never starts the installed programs | the clean-up tool reads that script first | REVERSIBLE
- The clean-up runs on its own branch made from the work branch, at most 5 findings per batch, each batch saved only after the named check passes | one bad batch can be undone alone | REVERSIBLE
- The whole named check runs after every batch, so the clean-up takes many hours of machine time | a shorter check could miss a break in another program | REVERSIBLE
- The results page is docs/refactor/clean-pass-2026-12.md, one row per finding | the two tests in tests/project-check read it | REVERSIBLE
- When the check passes at the end: build, install, restart the app, join into main and save online, as the user's opening words say; the online save is scanned for secrets and private names first | one approval for all end steps | REVERSIBLE
