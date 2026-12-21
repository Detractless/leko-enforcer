# true-vocabulary-ladder: one decision page

Date: 2026-12-11. Queue made with `queue new true-vocabulary-ladder true-ladder-pill-and-voice codebase-vocabulary-alignment --min-free-mb 5000`, status draft. Not approved, no branch made, zero `src/` edits, no cargo run. `main` is at `ce474c5`.

Drafts in this folder, in build order (44 criteria in all):

1. `true-ladder-pill-and-voice.md` (25 criteria): ladder file, core display names, the new guided questions, term help, pill footer and underlines.
2. `codebase-vocabulary-alignment.md` (19 criteria): renames with aliases, CLI hidden aliases, daemon and GLiDE message keys, Python cleanup, root agent notes, the banned-word scan.

## Step 1 results

| Check | Result |
| --- | --- |
| Branch | `main` at `ce474c5` |
| Uncommitted files | 77 = your 72 `.agent/*` and `.claude/locks.json` files, untouched and unstaged, plus the 5 queue files `queue new` made |
| Free SSD | 11,808 MB, floor 5,000 MB |
| Live lab | Port 8770 is held by Python (pid 28188); 3 `--stt-worker` and 2 `--isolation-worker` processes run from `~/bin/leko-voice` |
| `~/bin/*` | Links into `target/release/` (for example `~/bin/leko-pill` -> `target/release/leko-pill`). Any release build or `cargo test --release` in the normal target folder would replace live binaries |
| Debug build | `target/debug/` does not exist, so the first debug build is fresh. Guess: 3 to 5 GB in `target/ladder` with debug info off |
| GLiDE test folder | `target/glide-lab-model/` does not exist. Tests that need it get a temp `LEKO_GLIDE_MSI_DIR` so they never write into the real Leko folder |

## Findings that read differently in the code

| What the plan assumed | What the code shows |
| --- | --- |
| CLI renames get hidden aliases from the arg parser | There is no clap. Old names need a small alias table in `cli/src/arguments.rs`, plus the proof command tables |
| `allow_pack` is a field name | It is a stored value inside pending edits. Both spellings must be matched, and the old one kept as what gets written |
| Rules files tolerate extra keys | Every stored type uses `deny_unknown_fields`. Aliases are safe for reading, but writers must keep the old keys or a rollback breaks |
| Heartbeat `block_id`, `ActiveRules`, `RuleToScore` need aliases | They are never saved or sent, so they are plain renames |
| Python tests are partly live | 51 of 55 are dead: they import a `voice/` package with zero tracked files since `ee71e7a`. The `glide_router` tests are dead too. 4 CLI tests are live. Nothing in CI runs Python |
| `DeviceAction::Lock` is fine as is | "Lock" is a banned legacy word. Plan: rename to `LockScreen`, keep the stored spelling, show "Lock Screen" |
| The term hints can be edited freely | The voice guard only allows ui changes in `footer/`, `controller/` and 5 hook files. Contract 1 adds `term_hints/` to that list |
| One Topic list can hold every pack | The footer takes at most 12 options; 17 packs plus "Type topic" is 18, so the footer would be dropped (guess from the code, not seen on screen). Plan: 11 block packs plus "Type topic" |
| Turning on an allow pack | Today the reply says "Blocked work". Contract 1 fixes the wording |
| The banned-word scan can match plain whole words | Comments like "/// Lock the screen" and 9 Node test files with embedded `from voice.` Python would trip it. AC-015 now matches Door and Lock only as code names, labels only as exact quoted strings, and Python imports only in `.py` files (tightened 2026-12-11 before lock) |
| Add Pass can use a default pass cap | `PassCap` has no default. Contract 1 sets 3 Limited Passes per window |

## Queue-level choices

| # | Choice | Recommended |
| --- | --- | --- |
| Q1 | Branch | Make `feat/true-vocabulary-ladder` from `main` right before `queue open` |
| Q2 | Build folder | Everything builds in `target/ladder` with `CARGO_BUILD_JOBS=2` and `CARGO_PROFILE_DEV_DEBUG=0`; debug profile except the one pill build. `target/release` and `~/bin` are never touched |
| Q3 | Test folders | Each run makes a temp folder for `LEKO_GLIDE_MSI_DIR`, `LEKO_DIALOGUE_FILE` and `LEKO_PILL_SUPPORT_DIR` |
| Q4 | Disk | Keep the 5,000 MB floor. `target/ladder` is deleted only with your OK after merge |
| Q5 | Live swap | Nothing touches `main`, `~/bin/*` or LaunchAgents. Merge and swap are one step you approve after `[queue ready-to-merge]` |
| Q6 | On-screen runs | Exactly one: the release pill in `target/ladder/release/leko-pill`, at Contract 1's close, footer and term-hints files only (needs hands off the keyboard and mouse for a few minutes). Contract 2 has none |
| Q7 | Line cap | 349 lines per code file, 8 code files per folder, as the repo guards check |

Contract 1 closing command (`Verify-Timeout: 2400`):

```
T=$(mktemp -d) && export CARGO_TARGET_DIR=target/ladder CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=0 LEKO_GLIDE_MSI_DIR=$T/glide LEKO_DIALOGUE_FILE=$T/maeve-dialogue.toml LEKO_PILL_SUPPORT_DIR=$T/pill && cargo test --locked -p leko-core --test native_vocabulary && cargo test --locked -p leko-voice --test ladder_guard --test dialogue_spec --test term_help --test pill_footer_bridge --test guardrails --test website_rules_voice --test setup_dialogue --test multi_turn && cargo test --locked -p leko-pill term_spans && cargo build --release --locked -p leko-pill && LEKO_PILL_BIN=target/ladder/release/leko-pill node --test tests/ui/native/pill-native-footer.test.mjs tests/ui/native/pill-native-term-hints.test.mjs
```

Contract 2 closing command (`Verify-Timeout: 3600`, cargo only):

```
T=$(mktemp -d) && export CARGO_TARGET_DIR=target/ladder CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=0 LEKO_GLIDE_MSI_DIR=$T/glide LEKO_DIALOGUE_FILE=$T/maeve-dialogue.toml LEKO_PILL_SUPPORT_DIR=$T/pill && python3 tools/contract-runtime/check_structure.py && cargo test --locked -p leko-core -p leko-cli -p leko-daemon -p leko-voice -p leko-enforcers-browser -p leko-platform-macos -p leko-platform-android && cargo test --locked -p leko-glide --lib --test rule_vocabulary --test guardrails --test headless_unit && cargo test --locked -p leko-pill event_state
```

GLiDE runs `--lib` plus non-model tests only, since its whole-crate run includes slow model-folder tests (approved 2026-12-11).

If a whole-crate run hits a test that needs a real model or a screen, the re-probe after Contract 1 swaps in targeted `--test` names (an evidence-path change, which the queue allows).

## Contract 1 choices (true-ladder-pill-and-voice)

| # | Choice | Recommended |
| --- | --- | --- |
| C1-1 | Ladder file | `docs/vocab/leko-ladder.json` with rungs and a `questions` map; `leko-terms.json` stays the term file |
| C1-2 | Layer numbers | Layer = depth (parent plus 1). Penalty, Pass and Seal kinds become layer 2 (the audit skipped one) |
| C1-3 | Target questions | Apps / Websites / Whole Device, then the kind, then the value |
| C1-4 | Topic list | 11 block packs in Title Case plus "Type topic". The 6 allow packs stay voice and CLI only, and say "on", never "Blocked" |
| C1-5 | Whole Device inputs | Lock Screen / Log Off / Restart / Shut Down, then straight to Time-Based (no usage limits until the enforcer supports them), no penalty |
| C1-6 | Routine inputs | Weekdays 9 AM to 5 PM / Every Day 9 AM to 5 PM / Type days and hours |
| C1-7 | Usage inputs | Time Limit: 30 minutes a day / 1 hour a day / Type minutes. Session Limit: 3 a day / 5 a day / Type sessions. Both on an Always On Schedule |
| C1-8 | Add Pass defaults | Countdown / Typing / Physical / Mental Pass; 15 minute Timed Pass; 3 Limited Passes; Countdown Pass waits 300 seconds; goes through the seal check |
| C1-9 | Clash question | Apps / Websites / Apps and Websites (one rung that makes two rules) |
| C1-10 | Rule names | Brand name from voice's known-site list ("YouTube"), else the domain as written; app name for apps; Title Case pack name; device action name |
| C1-11 | List replies | "Topics on: gaming and social media." and "Custom Website Rules on: ..." |
| C1-12 | Terms | 23 terms, each a ladder rung; spoken-only words ("policy pack", "pack", "custom rule") are aliases in the ladder file; the read-out term list is built from the file |
| C1-13 | Verifier names | "Custom Verifier Seal" and "Custom Verifier Pass", since both Rust variants are `CustomVerifier` |
| C1-14 | Not in this queue | Guided setup for other seal kinds, Engagement Pass, Custom Verifier Pass, Rest-Of-Day Pass, Unlimited Passes |

## Contract 2 choices (codebase-vocabulary-alignment)

| # | Choice | Recommended |
| --- | --- | --- |
| C2-1 | Old and new keys | Read both, keep writing the old ones; flipping writers is a later change after the extension updates |
| C2-2 | CLI | New names in usage, old names and flags as hidden aliases in one table; `evaluate-rule` runs `check-status` |
| C2-3 | Daemon | Extension policy sends old and new keys; old routes stay as second paths to the same handlers |
| C2-4 | GLiDE messages | Both sides read old and new keys, write the old ones |
| C2-5 | Lock | `DeviceAction::LockScreen`, stored spelling unchanged |
| C2-6 | Scan scope | Skips only the approved hands-off paths (extension, `regions.mjs`, `glide/src/msi/`, the named GLiDE model files, `glide/tests/data/`) and the legacy vectors core checks on purpose. No file or line allowlist; other tests' ban lists are rebuilt from word parts |
| C2-7 | Scan location | `core/tests/banned_words.rs`, so CI runs it |
| C2-8 | Python | Delete the 51 dead files; trim dead paths and one dead test from the 4 live ones |
| C2-9 | Root notes | New root `CLAUDE.md` and `AGENTS.md` (the structure check does not scan the root) |
| C2-10 | Splits | Split daemon `evaluate.rs` (330), `policy.rs` (317), `usage_tracker` (347) and the ui controller (347) before renames add lines; group `core/src/models/` (at 8 files) |

## Risks

- Contract 2 is large: 19 criteria across 8 crates. The helper works crate by crate (core, cli, daemon and GLiDE, voice, ui, Python and docs, then the scan) so one failure points at one crate.
- An older live `maeve-dialogue.toml` will lose any edits to the 4 restructured question nodes; edits to other nodes are kept (Contract 1 AC-024).
- The first debug build size is a guess. If free space nears 5,000 MB the queue pauses rather than deleting anything.

To approve: `/contract queue open true-vocabulary-ladder`
