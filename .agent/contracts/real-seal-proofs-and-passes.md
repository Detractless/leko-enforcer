# Contract: real-seal-proofs-and-passes

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Every seal and every pass is unlocked only by a check Leko runs itself (a stored start time, a challenge Leko issued, a salted password hash, the rule's own verifier, a real window or schedule), so no CLI flag the caller types can claim a proof, a pass or focus time.

## Domains
Domains: cli, data

## Acceptance criteria
- AC-001: `--proof-typing`, `--proof-task`, `--proof-password`, `--proof-verifier`, `request-pass --pass`, `--elapsed-seconds`, `--engagement-pass` and the other pass-builder flags are refused on every command with a usage line on stderr and exit 2.
  - evidence: cli/tests/arguments.rs "self_claimed_proof_and_pass_flags_are_refused_with_usage_and_exit_2"
  - breaker: one command still accepts one of these flags and unlocks a seal or grants a pass.
- AC-002: `leko request-unseal RULE` stores the start time from the real clock; a countdown seal allows a weakening only once `wait_seconds` have passed, and the request expires 24 hours after it became due.
  - evidence: core/tests/proof_checks/delays.rs "countdown_unlocks_only_after_the_stored_start_plus_wait_and_expires_after_a_day"
  - breaker: `unseal_requested_at` is never set, is taken from the caller, or never expires so one request unlocks forever.
- AC-003: On the same boot a wait is measured with the monotonic uptime clock, so moving the wall clock forward does not shorten it; a wall clock more than 2 minutes behind the saved high-water mark refuses every unlock.
  - evidence: core/tests/proof_checks/clock_mark.rs "a_wall_clock_jump_forward_or_back_never_shortens_a_wait"
  - breaker: setting the Mac clock a day ahead satisfies a countdown, or setting it back reopens an expired pass window.
- AC-004: Commands that can unlock (edit-rule, toggle-custom-rule, disable-pack, delete-rule, queue-edit, request-pass, request-unseal) refuse `--at` and `--zone` with exit 2 and use the real clock and the macOS system zone; read-only commands keep both flags.
  - evidence: cli/tests/proof_flows/unseal_and_prove.rs "unlock_commands_refuse_at_and_zone_and_read_only_commands_keep_them"
  - breaker: `--at` in the future makes a queued edit or countdown due, or `--zone` moves an edit window.
- AC-005: A queued-delay seal lets only the queued edit that is due land, the enforcer tick applies due edits by itself, and a due edit never unlocks any other weakening.
  - evidence: core/tests/proof_checks/delays.rs "only_the_matching_due_queued_edit_lands_and_the_tick_applies_it"
  - breaker: any due edit unlocks every weakening, or due edits are never applied.
- AC-006: The typing check issues a random challenge of `length` characters with a nonce; a wrong answer, a reused or expired (10 minute) challenge, or an answer faster than 15 characters per second is refused.
  - evidence: core/tests/proof_checks/typing.rs "typing_needs_the_issued_challenge_once_within_ten_minutes_at_human_pace"
  - breaker: any text unlocks, the same challenge works twice, or a pasted answer arriving instantly passes.
- AC-007: `leko edit-rule` on a typing-sealed rule prints the challenge on stderr, reads the answer from stdin, prints the result on stdout and exits 0 only on a correct answer; a wrong or empty answer exits 1 and writes nothing.
  - evidence: cli/tests/proof_flows/unseal_and_prove.rs "edit_rule_on_a_typing_seal_asks_a_challenge_and_writes_only_on_a_correct_answer"
  - breaker: the challenge goes to stdout mixed with results, or a failed answer still saves the edit.
- AC-008: A partner password is saved as a salted PBKDF2-HMAC-SHA256 string (`pbkdf2-sha256$ITERATIONS$SALT$HASH`), read from stdin, compared in constant time, and 5 wrong tries lock it for 15 minutes.
  - evidence: core/tests/proof_checks/password.rs "partner_password_is_salted_hashed_checked_in_constant_time_and_rate_limited"
  - breaker: the password is stored or compared as plain text, two rules with the same password share a hash, or guessing is unlimited.
- AC-009: A rule saved by an earlier version with a raw `password_hash` still loads, is checked once and is rewritten as a salted hash on success, with an atomic save.
  - evidence: core/tests/proof_checks/password.rs "a_legacy_raw_password_is_checked_once_and_rehashed_atomically"
  - breaker: old rules fail to load, stay raw forever, or a crash leaves rules.json half written.
- AC-010: A custom verifier seal runs the rule's own spec (addon id and pinned sha256) and unlocks only on exit 0 with `status: "satisfied"` and the matching nonce; a missing addon, a changed sha, a prompt-kind recipe or a non-zero exit stays locked and the fallback seal applies.
  - evidence: core/tests/native_verifier.rs "the_rules_own_verifier_spec_runs_and_only_a_real_satisfied_exit_unlocks"
  - breaker: the caller picks the addon, no addon means unlocked, or a prompt recipe answers itself.
- AC-011: A task seal whose `task_spec` is a verifier spec runs like AC-010; a free-text task needs the task text typed back through the typing check.
  - evidence: core/tests/proof_checks/typing.rs "a_task_seal_runs_its_spec_or_asks_the_task_text_back"
  - breaker: a task seal unlocks with no check, or stays locked forever.
- AC-012: An edit-window seal allows a weakening only inside one of its windows in the system zone; an active-schedule seal only when the schedule is off now and stays off until now plus `buffer_minutes`.
  - evidence: core/tests/proof_checks/windows.rs "edit_windows_and_active_schedule_with_buffer_are_enforced"
  - breaker: `edit_window_ok` stays hard-coded false, or the buffer is ignored so an edit lands one minute before a block starts.
- AC-013: `request-pass` uses only the rule's own pass: a NoPass rule is refused, Physical and Mental are refused with a plain message, Engagement counts only tracked focus time, Countdown, Typing and CustomVerifier use the real checks, and the per-window cap still holds.
  - evidence: cli/tests/proof_flows/pass_request.rs "request_pass_uses_only_the_rules_own_pass_and_real_checks"
  - breaker: a pass is granted with no check, on a NoPass rule, or past its cap.
- AC-014: The daemon `/api/policy` lifts a rule's blocks only while its earned pass is active in pass-state, and blocks again when it ends; a missing or corrupt pass-state means no pass.
  - evidence: daemon/tests/policy_and_speech.rs "policy_lifts_a_rule_only_while_its_earned_pass_is_active"
  - breaker: an earned pass does nothing in the browser, or a broken pass-state file lifts every block.
- AC-015: Maeve's "start unlock for RULE" stores the countdown request, and Maeve still refuses every other seal unlock and every pass that needs a challenge.
  - evidence: voice_rs/tests/turn_context_and_pass_k.rs "maeve_starts_a_countdown_unlock_and_refuses_challenge_seals"
  - breaker: a voice-made countdown seal can never be unlocked, or voice unlocks a typing or password seal.
- AC-016: Proof state (unseal requests, challenges, tries, clock mark) is saved atomically in `STEM.proof-state.json`; a missing file means nothing started, a corrupt one is reported, refuses unlocks and is never overwritten, and running request-unseal twice keeps the first start time.
  - evidence: core/tests/proof_checks/proof_state.rs "proof_state_saves_atomically_and_a_corrupt_file_refuses_unlocks_without_overwrite"
  - breaker: a crash leaves a broken file, a corrupt file resets every wait, or a second request restarts the countdown.
- AC-017: Every changed code file stays at or under 350 lines, every folder at or under 8 entries, the protected extension files and `glide/src/msi/` stay unchanged.
  - evidence: cli/tests/guardrails.rs "shape_limits_protected_paths_and_fixed_flags_hold"
  - breaker: a new test or proof file pushes a folder to 9 entries or a file past 350 lines.

## Checklist coverage
- CLI-1 -> criterion:AC-001
- CLI-2 -> criterion:AC-007
- CLI-3 -> criterion:AC-016
- DATA-1 -> criterion:AC-016
- DATA-2 -> criterion:AC-014
- DATA-3 -> criterion:AC-009

## Edge cases
- `request-unseal` on a rule with no countdown seal -> AC-002
- The wall clock moved back after an unseal request -> AC-003
- A reboot between the request and the due time (monotonic clock resets; wall clock plus high-water mark is used) -> AC-003
- An answer pasted at once into a typing challenge -> AC-006
- Empty stdin for a typing or password prompt -> AC-007
- A corrupt proof-state file during an edit -> AC-016
- A verifier addon that hangs -> out-of-scope: the runner's existing timeout is kept as it is.
- A script that reads the challenge and types it at human pace -> out-of-scope: a local user who drives their own terminal cannot be stopped fully.
- Editing rules.json, proof-state or the binaries by hand, or with admin rights -> out-of-scope: needs a separate tamper contract.

## Out of scope
- Typing or password entry inside the pill; this contract uses stdin only.
- Real checks for Physical and Mental passes; they are refused until such a check exists.
- Protection against admin or root editing files, the clock source or the binaries.
- Any change to `glide/src/msi/`, `~/Projects/msi-kroko-stt`, the browser extension, or AI model speed (the Speed Lab owns model speed).
- Remote partner approval over the network.

## Decisions
- The self-claimed flags are removed, not hidden behind a test env var | an env var is as easy to set as a flag | REVERSIBLE
- Unlock flows are tested in-process through `run_with(clock, stdin, out)` seams with FixedClock; `--at`/`--zone` stay only on read-only commands | deterministic tests without a bypass in the shipped binary | REVERSIBLE
- Password hash is PBKDF2-HMAC-SHA256, 600000 iterations, 16-byte salt, using pbkdf2, hmac, sha2 and subtle already in Cargo.lock | builds offline with no new crates; scrypt would add salsa20 and password-hash | REVERSIBLE
- Physical and Mental passes are refused with a plain message | granting them with no check is the bypass this contract removes | REVERSIBLE
- Due queued edits are applied by the enforcer tick | a queued edit that never lands is not a delay, it is a lock | REVERSIBLE
- A legacy raw password is checked once and rehashed | keeps old rules working; live rules.json has 0 rules today | REVERSIBLE
- Countdown waits use mach continuous time on the same boot plus a wall-clock high-water mark | moving the clock should not shorten a wait | REVERSIBLE
- Typing pace limit is 15 characters per second | stops instant paste; it limits human typing, not any AI model | REVERSIBLE
- New tests go in `core/tests/proof_checks/` (replaces native_passes.rs, moved inside) and `cli/tests/proof_flows/` (replaces pass_request.rs, moved inside) | both test folders already hold 8 entries | REVERSIBLE
- New code goes in `core/src/domain/seal_eval/` (replaces seal_eval.rs), `core/src/store/proof_state.rs`, `core/src/io/clock_mark.rs` and `cli/src/commands/proofs/` (replaces request_pass.rs) | every full folder stays at 8 entries | REVERSIBLE
- The 2 Python tests that pass the removed flags switch to the new flows | tests/python/cli/test_enforcement_loop.py and tests/python/routing/test_voice_planned_features.py | REVERSIBLE
- Close with `done --run "cargo test --release --offline -p leko-core -p leko-cli -p leko-daemon -p leko-voice"` | covers every evidence file; no glide or model-speed tests | REVERSIBLE
