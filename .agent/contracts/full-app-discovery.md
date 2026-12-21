# Contract: full-app-discovery

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Maeve knows every app on this Mac (all 83 here, not only the top level of `/Applications`), understands a spoken or typed app name even when it is a little off, and the app question lists every app: running first, then A to Z, then `Type app name…`. Nothing gets slower on a turn and no new library is added.

## Domains
Domains: ui, data
Verify-Timeout: 3600

## Acceptance criteria
- AC-001: The scan finds apps in `/Applications` (up to 3 folders deep), `~/Applications`, `/System/Applications` and `/System/Applications/Utilities`, never looks inside a `.app` bundle, and adds any running app that lives outside those folders.
  - evidence: voice_rs/tests/app_catalog/main.rs "the scan finds apps in subfolders and system folders and never looks inside a bundle"
  - breaker: the scan stays one level deep, so an app in `/Applications/Utilities` or a vendor folder is missing; or it walks into a bundle and lists helper apps as real apps.
- AC-002: One app found twice (same bundle id through two folders or a link) is listed once, and two different apps with the same name are both kept and told apart by their folder ("TextEdit in Utilities").
  - evidence: voice_rs/tests/app_catalog/main.rs "one bundle id is listed once and same named apps say their folder"
  - breaker: dedupe is by display name, so the second of two different apps with one name disappears and can never be picked.
- AC-003: An app is named by its display name, then its bundle name, then its file name; an app with a missing or broken `Info.plist` is still listed by file name and the scan goes on.
  - evidence: voice_rs/tests/app_catalog/main.rs "an app with a broken info file is listed by its file name"
  - breaker: one unreadable `Info.plist` returns an error for the whole folder, so the catalog comes back empty.
- AC-004: The catalog is saved as `app-catalog.json` in the support folder by writing a temp file and renaming it, so a reader never sees a half-written file.
  - evidence: voice_rs/tests/app_catalog/main.rs "the app cache is written to a temp file and renamed"
  - breaker: the cache is written in place, so a crash mid-write leaves half a JSON file that the next launch reads.
- AC-005: A missing cache means a first scan; an empty or broken cache is reported once on stderr with its path and a full scan is used instead; the cache file is only replaced after a scan that finished, and a scan that fails halfway never replaces a good cache.
  - evidence: voice_rs/tests/app_catalog/main.rs "a broken app cache is reported and a failed scan never replaces a good one"
  - breaker: a scan that could not read `/Applications` saves its 0 apps over a good cache, so Maeve forgets every app until the next change.
- AC-006: A cache written in an older shape (no `version`, or a lower one) loads without a crash, counts as out of date and is rebuilt by the next scan.
  - evidence: voice_rs/tests/app_catalog/main.rs "an older app cache loads and is rebuilt"
  - breaker: a new required field makes the old cache fail to parse and the error is unwrapped, so the voice worker stops at launch.
- AC-007: Nothing on a turn walks a folder: the turn uses the last good list, a change in a scanned folder (an app added or removed) is picked up by a background rescan and shows on a later turn without a restart, and with no change there are 0 folder reads.
  - evidence: voice_rs/tests/app_catalog/main.rs "a turn reads no folder and a new app shows up without a restart"
  - breaker: the deeper scan runs inside the turn, so every reply waits on a walk of `/System/Applications`.
- AC-008: A name that is a little off still finds the app: an exact name or an alias from `voice_rs/dialogue/app-aliases.toml` ("vs code" for Visual Studio Code) wins, then a whole-word or prefix match, then a close spelling ("spotifi", "what's app") scored by a hand-written edit distance with a floor of 0.8; a running app wins a near tie.
  - evidence: voice_rs/tests/app_catalog/main.rs "a close spelling or an alias finds the app and a far one does not"
  - breaker: the floor is set too low, so "block slack" picks "Stocks" and the wrong app is blocked.
- AC-009: When two apps score within 0.05 of each other, Maeve does not guess: she asks "Which one?" in a new question `ask_which_app` whose options are those apps, and a pick or a spoken name carries on to the same next step as a normal app answer.
  - evidence: voice_rs/tests/dialogue_spec/app_question.rs "two close app matches ask which one"
  - breaker: the first of two near-equal matches is taken silently, so "block Adobe" picks whichever Adobe app sorted first.
- AC-010: Everyday words in a free sentence never become an app: "block YouTube at home", "what time is it", "block news sites" and "take notes on this" match no app, while "block the Notes app", saying "notes" as the answer to the app question, and typing "Notes" in the footer all pick Notes. The words that need the cue live in `app-aliases.toml`, not in Rust.
  - evidence: voice_rs/tests/app_catalog/main.rs "everyday words only match an app with the word app or inside the app question"
  - breaker: adding the 61 system apps makes "block YouTube at home" also target the Home app.
- AC-011: When the answer to the app question matches no app (best score under 0.8), nothing is guessed: Maeve says she can't find an app called that on this Mac and shows the app list again.
  - evidence: voice_rs/tests/dialogue_spec/app_question.rs "an unknown app name is not guessed and the list is offered again"
  - breaker: the best match is taken whatever its score, so a made-up name blocks a real app.
- AC-012: The app question lists every app with no cap: running apps first (A to Z among themselves), then the rest A to Z ignoring case, then `Type app name…` last; with 83 apps the footer has 84 options, and the old pin of 6 options is replaced by this order.
  - evidence: voice_rs/tests/dialogue_spec/app_question.rs "the app question lists every app with running apps first"
  - breaker: `.take(5)` stays in one path, so the list still stops at 5 apps.
- AC-013: The pill accepts a footer of up to 512 options and still refuses a longer one with a clear reason; an app name longer than 80 characters is shortened with an ellipsis by the sender, so one long name never makes the whole footer disappear.
  - evidence: ui/src/native/footer/payload.rs "a footer with 84 options is shown and one with 513 is refused"
  - breaker: the cap stays at 12, so the 84-option footer is thrown away as broken and the user sees no options at all.
- AC-014: With 84 options the counter ("12/84") is never cut and the label gives way to it at the smallest and the largest card size.
  - evidence: ui/src/native/footer/app_discovery/mod.rs "a three digit option count keeps its counter at the smallest and largest card"
  - breaker: the label takes the room, so the counter is clipped to "12/8" and the user cannot tell how long the list is.
- AC-015: Without a mouse, the arrow keys still move one option at a time, and typing a letter on a list jumps to the first option that starts with it (again for the next one); it does nothing while the type box is open.
  - evidence: ui/src/native/footer/app_discovery/mod.rs "typing a letter jumps to the first option that starts with it"
  - breaker: the only way to reach "Zoom" is 80 presses of the arrow key.
- AC-016: The three states work: no apps found gives a footer with only `Type app name…` and Maeve says she found none; before the first scan ends the question uses the cache or the running apps and never waits; an unreadable folder is skipped with one stderr line and the other folders are still listed.
  - evidence: voice_rs/tests/app_catalog/main.rs "no apps a scan still running and an unreadable folder each give a usable list"
  - breaker: an unreadable `~/Applications` aborts the scan, so the footer is empty on a Mac without that folder.
- AC-017: No new library: `Cargo.lock` is unchanged, the tests run with `--locked`, and `voice_rs/Cargo.toml` names no fuzzy-match or folder-walk crate.
  - evidence: voice_rs/tests/app_catalog/main.rs "no fuzzy match or folder walk crate was added"
  - breaker: `strsim` or `walkdir` is added for 30 lines of work and the lock file changes.
- AC-018: After the change every code file is at most 349 lines, every folder holds at most 8 code files (`tools/contract-runtime/check_structure.py` passes), `voice_rs/src/main.rs` gains no logic, and nothing in `src/blocker-extension/`, `glide/src/msi/` or the GLiDE model files changes.
  - evidence: voice_rs/tests/app_catalog/main.rs "the app catalog keeps layout caps and leaves protected files unchanged"
  - breaker: the new matcher is added to `target_slot.rs` and pushes it past the cap, or a ninth file lands in `ui/src/native/footer/`.

## Checklist coverage
- UI-1 -> criterion:AC-016
- UI-2 -> criterion:AC-015
- UI-3 -> criterion:AC-014
- DATA-1 -> criterion:AC-004
- DATA-2 -> criterion:AC-005
- DATA-3 -> criterion:AC-006

## Derived checklist
Not used: the Domains line names `ui` and `data`.

## Edge cases
- A Mac with no `~/Applications` folder -> AC-016
- Two copies of one app (same bundle id) in `/Applications` and `~/Applications` -> AC-002
- An app renamed or deleted while the voice worker runs -> AC-007
- An app name over 80 characters -> AC-013
- "block news sites" on a Mac that has the News app -> AC-010
- A name half way between two apps ("adobe") -> AC-009
- The cache file cut off halfway by a crash -> AC-005
- An app bundle that is a broken link -> AC-003
- More than 512 apps on one Mac -> out-of-scope: the list is cut at 511 apps plus `Type app name…`, running first; no Mac in use here is near that.
- Apps on other volumes or inside `/Library` -> out-of-scope: only the four folders and running apps are scanned.

## Out of scope
- Any Teacher, playbook or network work (contracts 2 and 3).
- Changing how websites or policy packs are matched.
- A search box inside the footer list; `Type app name…` and the letter jump cover it.
- An on-screen run of the pill suites; this contract is proven by headless tests only.
- Renaming or re-reading existing rules that already name an app.

## Decisions
- New code lives in `voice_rs/src/app_catalog/` (scan, bundle names, running apps, name match, scan cache) and `dialog/setup/installed_apps.rs` becomes a thin re-export | `dialog/setup` and `dialog/spec` are near or at the 8-file cap, and contract 3 needs the same matcher for its payload | REVERSIBLE
- Edit distance is about 30 hand-written lines in `app_catalog` | keeps `Cargo.lock` at 0 changes (D2) | REVERSIBLE
- Aliases and the everyday-word list are data in `voice_rs/dialogue/app-aliases.toml` | words can be fixed without a rebuild of logic and are easy to review | REVERSIBLE
- Everyday-named apps need the word "app" in a free sentence | 61 system apps include Home, Clock, News, Notes, Maps and Music; without the cue normal sentences would target them | REVERSIBLE
- Close-spelling matching runs only on the answer to the app question, a typed name, or a name next to the word "app"; free sentences keep today's exact whole-name rule plus aliases | keeps today's routing of normal sentences unchanged | REVERSIBLE
- The pill's option cap goes from 12 to 512; the 80-character label cap stays | 84 options are needed now and 512 leaves room; the label cap protects the layout | REVERSIBLE
- The letter jump and the long-list tests go in a new `ui/src/native/footer/long_list/` folder, and the app-question tests in a new `voice_rs/tests/dialogue_spec/app_question.rs` | `ui/src/native/footer/` already holds 8 code files, `mode.rs` has 29 lines to spare, `layout.rs` 26 and `flows.rs` 77 | REVERSIBLE
- The cache is one JSON file with a `version` number, keyed by the scanned folders' change times | a cold scan of 4 folders is done once per change, not once per launch | REVERSIBLE
- Tests build with `CARGO_TARGET_DIR=target/ladder`, never `--release` into the normal target folder | `~/bin/*` link into `target/release` | REVERSIBLE
- Tests set `LEKO_GLIDE_MSI_DIR`, `LEKO_DIALOGUE_FILE` and the support folders to a temp folder | otherwise a test run writes into the real Leko folder | REVERSIBLE
