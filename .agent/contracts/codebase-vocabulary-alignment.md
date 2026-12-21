# Contract: codebase-vocabulary-alignment

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
The code, CLI and docs use the same ladder words the user hears: "block" is only a verb, rule parts carry their ladder names, and a repo-wide scan proves no legacy or rule-noun word is left. Nothing breaks on the way: rules files, pending edits, the browser extension, the GLiDE router and old CLI commands all keep working through aliases.

## Domains
Domains: cli, data
Verify-Timeout: 3600

## Acceptance criteria
- AC-001: A rules file saved by the build at `ce474c5` (with a pending `allow_pack` edit, a whole device "lock" rule, a routine, a usage limit and an earned pass) loads after the renames, and saving it again writes the same keys and values it had.
  - evidence: core/tests/native_vocabulary.rs "a rules file saved before the renames loads and saves the same keys"
  - breaker: a renamed field has no `#[serde(alias)]`, so `deny_unknown_fields` rejects every existing rules file and the daemon starts with no rules.
- AC-002: A pending edit written as `allow_pack` or as `allow_policy_pack` is applied the same way, and new pending edits are still written as `allow_pack`.
  - evidence: core/tests/native_vocabulary.rs "a pending edit named allow pack or allow policy pack applies the same"
  - breaker: the queued edit from before the update matches no branch, so a sealed user's approved policy pack change is silently dropped.
- AC-003: `DeviceAction::Lock` becomes `DeviceAction::LockScreen` with display name "Lock Screen", and its stored and spoken spelling stays exactly as it is today.
  - evidence: core/tests/native_vocabulary.rs "lock screen keeps its stored spelling"
  - breaker: the variant rename changes the JSON to "lock_screen", so an existing whole device rule fails to load.
- AC-004: A rules file with an unknown key, or a broken one, is reported plainly with the file path and left byte for byte unchanged; renamed aliases do not turn on unknown-key tolerance.
  - evidence: cli/tests/store_atomic.rs "a rules file with an unknown key is reported and left untouched"
  - breaker: `deny_unknown_fields` is dropped to make the aliases work, so a typo in rules.json is ignored and the rule silently stops working.
- AC-005: The CLI usage text shows only the new names (`list-policy-packs`, `enable-policy-pack`, `disable-policy-pack`, `*-custom-website-rule`, `start-pomodoro-schedule`, `rules import`, `custom-verifier`, `--rules-file`, `--yes-description`, `--no-description`, `--engagement-pass-seconds`, `--timed-pass-minutes`, `--limited-passes`, `--rest-of-day-pass`), and every old name and flag still runs the same command without being listed.
  - evidence: cli/tests/arguments.rs "old command and flag names still work but usage shows only the new names"
  - breaker: `--store` is renamed with no alias, so the LaunchAgent and the 4 live Python tests that pass `--store` fail to start.
- AC-006: A wrong or missing argument, old or new name, prints one usage line to stderr and exits with a non-zero code.
  - evidence: cli/tests/arguments.rs "a wrong or missing argument prints usage and exits non zero"
  - breaker: an old hidden flag with no value is taken as a positional name and the command runs with an empty rules file path.
- AC-007: Results still go to stdout and errors to stderr after the renames, and the JSON output of `check-status` and `list-policy-packs` keeps every key it had and only adds new ones.
  - evidence: cli/tests/output_modes.rs "results go to stdout and errors to stderr after the renames"
  - breaker: `check-status --json` renames `policy_triggered` in place, so the pill and the daemon pickup read nothing.
- AC-008: Turning on a policy pack that is already on, or turning off one that is off, changes nothing, exits 0 and says so; running it on an empty rules file is safe.
  - evidence: cli/tests/arguments.rs "turning a policy pack on twice is safe and says it was already on"
  - breaker: a second `enable-policy-pack gaming` adds the pack twice and the extension shows a duplicate.
- AC-009: `evaluate-rule` gives the same output and exit code as `check-status`, and the CLI says "Unseal started" and "15 minute lockout" instead of "Unlock started" and "15 minute lock".
  - evidence: cli/tests/status_evaluate.rs "evaluate rule gives the same answer as check status"
  - breaker: folding `evaluate-rule` into `check-status` drops its exit code, so scripts that check it see success for a broken rule.
- AC-010: The daemon's extension policy sends every old key (`blocked`, `allow_only`, `allowed`, `mechanic`, `rule_title`, `policy_triggered`, `rule_id`, `domain`, `version`, `verdict`, `shadow_mode`, `flagged_blocks`, `retry_in_ms`) with the same values as before, plus the new keys (`enforced_sites`, `allow_only_websites`, `allowed_sites`, `rule_kind`, `rule_name`, `rule_triggered`) holding the same values.
  - evidence: daemon/tests/rule_vocabulary/main.rs "the extension policy sends old and new keys with the same values"
  - breaker: `BlockedSite` is renamed with a serde rename on the struct, so the extension reads no `blocked` list and stops blocking every site.
- AC-011: The old daemon routes (block handoff, policy version, policy events) and the new `/api/rule-handoff`, `/api/rules-version` and `/api/rules-events` give the same answer for the same request.
  - evidence: daemon/tests/rule_vocabulary/main.rs "old and new rule routes give the same answer"
  - breaker: the old route is removed, so the installed extension polls a 404 and never sees a rule change.
- AC-012: GLiDE and the daemon read each other's messages under old and new keys (`rule` or `custom_website_rule`, `policy_triggered` or `rule_triggered`, `custom_rules` or `custom_website_rules`) and still write the old keys.
  - evidence: glide/tests/rule_vocabulary/main.rs "glide and the daemon read old and new message keys"
  - breaker: the daemon is updated but the running glide worker is not, so every custom website rule check fails and pages load unchecked.
- AC-013: In voice, `BlockDraft`, `OfferBlock`, `confirm_block` and the other rule-noun names become `RuleDraft`, `OfferRule`, `confirm_rule` and so on; a `block_handoff` event and a `rule_handoff` event both apply the rule, and voice still sends `block_handoff`.
  - evidence: voice_rs/tests/ladder_guard/renamed_names.rs "a block handoff and a rule handoff both apply the rule"
  - breaker: voice listens only for `rule_handoff` while the daemon still sends `block_handoff`, so a rule built on the website never reaches Maeve.
- AC-014: The pill shows the same state for a "blocked" event and an "enforced" event, and its flash text reads "{rule name} is on" instead of "Blocked".
  - evidence: ui/src/native/controller/event_state.rs "blocked and enforced events show the same pill state"
  - breaker: the pill matches only "enforced" while the CLI still sends "blocked", so a rule turning on shows nothing.
- AC-015: A scan of every tracked `.rs`, `.toml`, `.json`, `.mjs`, `.md` and `.py` file finds zero banned words, matched case-sensitive and as whole tokens (a token edge is any character that is not a letter, digit or underscore): the legacy names BlockSpec, outsideHours, everyOpen and blocked_hours anywhere; Door and Lock only when used as a name (right after `::`, or right before `,` `)` `}` `{` `=>` a quote, a backtick or the line end), so `OnceLock`, `LazyLock`, `RwLock`, `.lock()`, `LockDown`, "Lock Screen" and prose such as "Lock the screen" never match; the rule-noun names BlockDraft, OfferBlock, confirm_block, offer_block, focus_block, apply_block, block_draft and block_gone; the old flat labels only as the exact quoted strings "Policy pack" and "Custom rule", so the lowercase spoken aliases ("policy pack", "custom rule", "lock") in `leko-ladder.json` and `maeve.toml` never match; and `from voice.` or `import voice.` lines in `.py` files. Docs (USER_VOCABULARY.md, CLAUDE.md, AGENTS.md) state the rule by pointing to `core/tests/banned_words.rs` instead of spelling the banned words. The only skipped paths are the permanent ones in Decisions.
  - evidence: core/tests/banned_words.rs "no banned legacy or rule noun word is left in tracked source"
  - breaker: a new file in glide/src/router says `BlockDraft` and nothing fails, because the scan only reads voice_rs.
- AC-016: The scan has no allowlist of files or lines; it builds its own word list and every other test's ban list from word parts, it fails on a banned word planted in a temp file, and it stays silent on a planted sample holding `OnceLock`, `LazyLock`, `RwLock`, `.lock()`, `LockDown`, "/// Lock the screen", "Block YouTube for an hour" and the lowercase aliases "policy pack", "custom rule" and "lock".
  - evidence: core/tests/banned_words.rs "the scan catches a planted word and has no allowlist"
  - breaker: the scan skips `native_vocabulary.rs` by name to hide its own ban list, so a banned word later added to that file is never caught.
- AC-017: The 51 dead Python files under `tests/` are removed; the 4 live ones (`test_device_cli_preview.py`, `test_addon_runner.py`, `test_native_passes.py`, `test_enforcement_loop.py`) and `tools/glide-export/tests/test_export.py` remain, and no remaining Python file reads or imports the removed `voice/` folder.
  - evidence: core/tests/banned_words.rs "only live python tests remain and none reads the removed voice folder"
  - breaker: `test_enforcement_loop.py` is deleted whole, so the only test of `enforce --once --dry-run` is lost with the dead one.
- AC-018: A root `CLAUDE.md` and `AGENTS.md` point to `docs/vocab/USER_VOCABULARY.md` and `docs/vocab/leko-ladder.json`, state that "block" is a verb only and point to `core/tests/banned_words.rs` for the banned list without spelling it, list the protected paths, and give the targeted test commands with `CARGO_TARGET_DIR=target/ladder`.
  - evidence: core/tests/banned_words.rs "root agent notes point to the ladder and the naming rules"
  - breaker: the notes give the plain `cargo build --release` command, so the next agent overwrites the live `~/bin` binaries.
- AC-019: After the renames every code file is at most 349 lines and every folder holds at most 8 code files (`tools/contract-runtime/check_structure.py` passes); files near the cap (daemon `evaluate.rs`, `policy.rs`, `usage_tracker`) are split before they grow; the guard tests that pin file names are updated in the same change; and nothing in `src/blocker-extension/`, `src/page-regions/regions.mjs`, `glide/src/msi/` or the GLiDE model files changes.
  - evidence: cli/tests/guardrails.rs "renames keep layout caps and leave protected files unchanged"
  - breaker: renaming `BlockedSite` pushes `policy.rs` from 317 to 352 lines, or a rename touches `glide/src/prompt.rs` and changes what the router model sees.

## Checklist coverage
- CLI-1 -> criterion:AC-006
- CLI-2 -> criterion:AC-007
- CLI-3 -> criterion:AC-008
- DATA-1 -> out-of-scope: the atomic save in leko-core's store is not changed; only the field names around it change, and they keep writing the old keys
- DATA-2 -> criterion:AC-004
- DATA-3 -> criterion:AC-001

## Edge cases
- A sealed rule has a queued `allow_pack` edit made before the update -> AC-002
- A LaunchAgent or script still passes `--store` and `enable-pack` -> AC-005
- The extension installed in Chrome is the old build and never updates -> AC-010
- The daemon is restarted on the new build while the glide worker is still the old one -> AC-012
- A user runs `enable-policy-pack` with no pack name -> AC-006
- A rules file has the new `allow_policy_pack` spelling but is read by the old build after a rollback -> out-of-scope: writers keep the old keys until a later flip, so a rollback never sees the new spelling unless written by hand
- The word "Lock" appears in "Lock Screen" or "lockout" -> AC-015
- A planted banned word in a skipped protected path -> AC-016
- Rust std names such as `OnceLock` and `RwLock`, or a user command "Block YouTube" in a test -> AC-016
- A Node test file runs embedded Python that imports the removed `voice.` package -> out-of-scope: the import check reads `.py` files only; the 9 such Node files are listed for a later cleanup (decision below)

## Out of scope
- Flipping writers to the new keys and removing the old aliases (a later change, after the extension updates).
- Changing the browser extension, `regions.mjs`, the GLiDE model prompts, labels or weights.
- Any change to the ladder questions or the pill footer (Contract 1).
- Any on-screen UI run.

## Decisions
- Read old and new names, but keep writing the old keys and values | a rollback to the `ce474c5` build still loads every file, and the extension and old glide worker keep working | REVERSIBLE
- Old CLI names live in one hidden alias table in `cli/src/arguments.rs` plus the proof command tables | the CLI has no clap, so hidden aliases need a small table of its own | REVERSIBLE
- Old daemon routes stay as second paths to the same handlers | the installed extension cannot be updated in this queue | REVERSIBLE
- The scan's permanent skipped paths are `src/blocker-extension/`, `src/page-regions/regions.mjs`, `glide/src/msi/`, the GLiDE model files (`glide/src/prompt.rs`, `types.rs`, `tokenizer.rs`, `model_store.rs`, `pass_k/prompts.rs`, `pass_k/stages.rs`, `glide_cpu_bench/manifest.rs`, `q8_gates/self_contained.rs`), `glide/tests/data/`, and the legacy test vectors `vectors/` and `extension-vectors/` | these are approved hands-off scope (D5) or legacy inputs core checks on purpose, not a temporary allowlist | REVERSIBLE
- The scan lives in `core/tests/banned_words.rs` | CI runs only core, cli, enforcers and platform tests, and `check_structure.py` skips `core/tests/` | REVERSIBLE
- Delete the 51 dead Python files and trim the dead paths and one dead test from the 4 live ones | they import a `voice/` package with zero tracked files since `ee71e7a`, and nothing in CI runs them | REVERSIBLE
- `PolicyPack` and its helpers move out of `core/src/models/target.rs` into a new `core/src/models/` subfolder | `core/src/models/` already holds 8 files | REVERSIBLE
- Large files near the cap are split before renames add lines | daemon `evaluate.rs` is at 330, `policy.rs` at 317, `usage_tracker` at 347, the ui controller at 347 | REVERSIBLE
- The 9 Node test files that run embedded Python against the removed `voice/` package (`tests/voice/` 7 files, `tests/collector/clean_summaries.test.mjs`, `tests/voice-script-fixtures.mjs`) stay as they are and are listed for a later cleanup | the approved cleanup covers `tests/python/` only, and nothing is deleted without approval | REVERSIBLE
- Rule name templates starting "Block " are checked by Contract 1 AC-005 in `maeve.toml`, not by the repo scan | "Block YouTube for an hour" is a valid verb sentence used in many tests | REVERSIBLE
- No on-screen UI run; the closing run is cargo only in `target/ladder` | the user asked for zero UI runs here, and `target/release` holds the live binaries | REVERSIBLE
- `tests/ui` (10 files) and `tests/ui/native` (14 files) are regrouped into feature subfolders with their relative imports fixed, so `check_structure.py` passes for AC-019 | both folders already fail the check on main, and AC-019 needs it to pass; the moved on-screen tests are checked with `node --check` and an import path check, not run | REVERSIBLE
