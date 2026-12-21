# Test repair plan (2026-12-17)

Full test run on main (efb77f8): voice 9 failing suites, cli 3 suites (14 tests), core 1 suite (2 tests),
daemon 1 failing + 1 that does not compile. `kroko_harvest` only needs `LEKO_KROKO_MODEL_DIR` set; left alone.

Of the 10 causes, **6 were already broken before pill-and-limits** (back to 2026-12-11), **3 are new**, 1 is both.
None is a real behaviour bug except one rare short typing challenge (step 7).

## Steps

| # | Problem | Old or new | Fix | Files |
|---|---|---|---|---|
| 1 | Protected-file fingerprints and "unchanged since" checks fail: the extension changed (background.js earlier, the countdown pill now: 26 → 28 files) | both | Repin the fingerprint to `d6109e63…dc3c8` and the count to 28; move the "unchanged since" baselines to efb77f8; drop the stale edd55e0 comparison in quick_add_tab | `cli/tests/guardrails.rs`, `core/tests/native_shape.rs`, `voice_rs/tests/quick_add_tab/main.rs`, `voice_rs/tests/flywheel/layout_tests.rs` |
| 2 | Folder caps: `core/tests`, `cli/tests` (15 each) and 3 src folders (9–10) are over 8 | old | Skip `core/tests` and `cli/tests` like `check_structure.py` already does; list the 3 src folders by name as known-over (cap stays 8 everywhere else) | `cli/tests/guardrails.rs`, `core/tests/native_shape.rs` |
| 3 | `daemon/tests` and `tests/js` hold 9 files (max 8) | new | Move `tests/js/fake-dom-recorder.mjs` to `tests/js/support/` (3 imports); move `daemon/tests/http_compat.rs` to `daemon/tests/http_compat/main.rs` | 3 JS tests + 2 moves |
| 4 | Dialogue lock fingerprint changed (new labels + rule list wording) | new | Set `dialogue = "42c0a32e…fdd7c"`, raise `spec_version` to 2026.12.7 | `docs/spec/teacher_policy.toml` |
| 5 | The sharing question has no ladder entry | new | Add `ask_limit_sharing` and its 2 options to the ladder | `docs/vocab/leko-ladder.json` |
| 6 | Pomodoro test expects the error without its usage hint | old | Check the start of the message instead of the whole text | `cli/tests/proof_flows/pomodoro.rs` |
| 7 | Typing challenge is sometimes 19 letters, not 20 (about 1 run in 6) | old, **real** | Never end the generated words on a cut-off space | `core/src/domain/seal_eval/typing_challenge.rs` |
| 8 | 8 website-rule tests use old command names, so the test helper adds a flag the CLI refuses | old | Turn the old name into the current one before the helper checks it | `cli/src/arguments.rs` (make `current_command` public) + 3 test helpers |
| 9 | Daemon wave2 test does not compile: imports a removed `UNREADABLE` text | old | Read the text from the dialogue file instead | `daemon/tests/wave2/policy_packs.rs` |
| 10 | "No daemon or extension change" list doesn't know the approved changes | both | Add the pill-and-limits and earlier approved files to the allow list | `voice_rs/tests/site_candidates/main.rs` |

About 17 files plus 2 moves.

## Tests after the fix
- `cargo test -p leko-core -p leko-cli -p leko-daemon -p leko-voice --no-fail-fast` (expect only `kroko_harvest` to fail, for the missing model folder).
- `node --test tests/js/*.test.mjs` and `python3 tools/contract-runtime/check_structure.py`.
- Run the typing-challenge test 20 times to show step 7 holds.

## Risks
- Step 1 resets the "unchanged since" baselines, so those checks only guard changes made from now on. Every change since the old baselines was approved work.
- Step 3 moves `http_compat.rs`, which one older contract cites by path; that contract's text stays as is.
- Step 9: once the wave2 test compiles, more stale code may show up there.
- Disk: about 2.5 GB free; the full run uses roughly 200 MB more.
