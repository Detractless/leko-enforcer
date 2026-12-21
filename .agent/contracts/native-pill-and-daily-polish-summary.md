# F6a native pill: summary (stopped before merging)

Saved online as branch `feat/native-pill-and-daily-polish`, commit `f9d2db6`. Nothing is merged into `main`. The running LaunchAgents and all 6 live binaries are untouched: they were restored after every build and checked with SHA256.

## Criteria (contractctl verify: 12 of 12, test command passed)

| # | What a user can check | Evidence | Result |
|---|---|---|---|
| AC-001 | The pill starts with no WebView and no WebKit helpers | `tests/ui/native/pill-native.test.mjs` | pass, 0 child processes, no WebKit loaded |
| AC-002 | Idle memory 12 MB or less, 14 MB or less after cards | same file | pass, 6.7 MB idle, 8.6 MB after 10 cards |
| AC-003 | Same message protocol as the web pill | `pill-native-bridge.test.mjs` | pass |
| AC-004 | Every state has the same size, marks and timing | `pill-native-states.test.mjs` | pass |
| AC-005 | Pure gray light and dark palettes that follow settings | same file | pass, 0 non-gray pixels, theme change seen within 2 s |
| AC-006 | Reply card reveal, tables, wrap, scroll, close | `pill-native-card.test.mjs` | pass |
| AC-007 | Move mode, arrow keys and drag move and save the pill | `pill-native-input.test.mjs` | pass |
| AC-008 | Clicks pass through the clear area, hover reported once | same file | pass |
| AC-009 | Press, hold, click and hotkey send the same push to talk events | same file | pass |
| AC-010 | A long hold or a lost mouse up never leaves the pill stuck | same file | pass |
| AC-011 | A panicking or silent voice turn returns the pill to idle | `voice_rs/tests/turn_watchdog/main.rs` | pass |
| AC-012 | Layout rules, protected paths and digest unchanged, no long dashes | `cli/tests/guardrails.rs` | pass |

## Memory, before and after

| Measure | Old WebView pill | New native pill |
|---|---|---|
| Footprint at idle | about 47 MB with helpers (24 MB main process alone) | 7.0 MB |
| RSS at idle | about 133 MB with helpers | 21.8 MB |
| WebKit helper processes | 3 | 0 |
| Footprint after cards | not measured | 8.7 MB after 13 cards, 9.6 MB after 36 |
| CPU at idle | not measured | 0.0%, 0 CPU time over 20 s |

## Found and fixed during verification

- Memory after cards crept up (17 MB after 36 cards) even with 0 leaks: freed card memory stayed counted until macOS reclaimed it. The pill now returns freed memory when a card closes, so it stays flat near 9.6 MB.

## Tests run

- Rust: core, cli, daemon, voice, pill: 277 passed, 0 failed. Glide guardrails: 7 passed.
- tests/ui runner: 14 of 14 files pass. The 8 old web-pill files now test the native pill, with every test name kept (finished contracts cite them).

## Open items, not caused by this work

- `cli/tests/proof_flows` "edit_rule_on_a_typing_seal..." fails about 2 of 3 times when all tests run in parallel and passes 3 of 3 alone. It is a typing speed timing test, and this branch changes no cli, core or daemon source.
- `tests/python/cli/test_native_passes.py` and `test_enforcement_loop.py` still fail because they read the Python voice files removed in an earlier change. Their web-pill paths are updated here.

## To finish later

1. Back up the live pill and swap in the new one, then restart only `com.leko.pill`.
2. Close the contract with: `/contract done native-pill-and-daily-polish` using the run command in the scratch script `f6-verify.sh` (Rust tests, then the tests/ui runner).
3. Then the small F6b contract, `gardener-blocked-scene`.
