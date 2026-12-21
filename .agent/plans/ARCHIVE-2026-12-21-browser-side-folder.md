# Plan records recovered from the Universal browsers, zero rules, snail loader side folder (2026-12-21)

Copied word for word from the unsaved notes in `leko-enforcer-ubz`. History only.

## universal-browsers-zero-rules-snail

### core/src/domain/enforcement_bridge/browser_guard/browser_classifier.rs
**Purpose:** Decide from an app's facts whether it is a real browser, skipping Electron, CEF, nwjs, menu bar, system and Leko apps.
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `rg -n -e "Electron" -e "LSUIElement" core cli platform` finds no app classifier; only the 16-id catalog exists.
**Failure paths:** An app with missing facts is not a browser and the reason says why.
**Criterion:** AC-001: A pure classifier in core decides from an app's facts whether it is a browser.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### core/src/domain/enforcement_bridge/browser_guard/data_root_scan.rs
**Purpose:** Find Chromium user-data folders under Application Support at depth 1 to 3.
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `rg -n -e "Local State" core cli platform` finds nothing; host_manifests.rs only knows fixed paths.
**Failure paths:** An unreadable Local State is reported and skipped; symlinks and skip-listed folders are never entered.
**Criterion:** AC-004: The data-root scanner walks ~/Library/Application Support at depth 1 to 3 and accepts only real Chromium roots.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### platform/macos/src/browser_host/bundle_facts.rs
**Purpose:** Read an app bundle's Info.plist and framework facts into AppFacts.
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `rg -n -e "Info.plist" -e "NSBundle" platform` shows only bundle id lookups for running apps.
**Failure paths:** A missing or broken Info.plist returns no facts and never panics.
**Criterion:** AC-002: platform/macos reads those facts from a real .app folder.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### platform/macos/tests/bundle_facts.rs
**Purpose:** Check bundle facts are read from XML and binary Info.plist files and bad bundles are skipped.
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `rg -n -e "Info.plist" platform/macos/tests` finds no such test.
**Failure paths:** Fixture bundles live in temp dirs only.
**Criterion:** AC-002: platform/macos reads those facts from a real .app folder.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/src/browser_guard/browser_discovery.rs
**Purpose:** Combine the seed list with classified regular running apps and rate-limit host manifest rescans.
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `rg -n -e "KNOWN_BROWSERS" cli/src` shows running_browsers.rs only matches the fixed list.
**Failure paths:** A rescan error is reported and retried later, never fatal to the guard tick.
**Criterion:** AC-003: Running browsers are the 16 seeded bundle ids plus any running app the classifier accepts, counted only when it is a regular GUI app.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/tests/website_rules/browser_discovery.rs
**Purpose:** Check the classifier, dynamic running browser detection and the data-root scanner.
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `rg -n -e "classif" cli/tests` finds no browser classifier test.
**Failure paths:** Temp folders only; never the real ~/Library.
**Criterion:** AC-001: A pure classifier in core decides from an app's facts whether it is a browser.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/tests/website_rules/zero_rules_packs.rs
**Purpose:** Check nsfw and streaming start off, turn on and off by CLI, and that zero rules disarm the guard.
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `rg -n -e "ALWAYS_ON" cli` shows nsfw and streaming are refused as always on.
**Failure paths:** Temp rules files only.
**Criterion:** AC-010: nsfw and streaming are block packs that start off.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### glide/tests/website_speed/nsfw_streaming_packs.rs
**Purpose:** Check enabled nsfw and streaming packs block, allow-packs never override them, and off packs never run.
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `rg -n -e "nsfw_overridable" glide` shows the trees always run today.
**Failure paths:** None of its own.
**Criterion:** AC-012: When the nsfw or streaming pack is on, glide blocks pages in that tree, and no allow-pack ever exempts a page from either.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### src/blocker-extension/ui/snail-loader.js
**Purpose:** Draw and animate the hand-drawn snail loader and its status text inside the page cover.
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `rg -n "Verifying page security" src/blocker-extension` shows the old text-only cover in inspection_curtain.js.
**Failure paths:** If the font fails to load a handwriting fallback is used; reduced motion draws one still frame.
**Criterion:** AC-016: The page cover shows the hand-drawn snail and the status text Checking page contents... in Patrick Hand.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### tests/js/snail-loader.test.mjs
**Purpose:** Check the snail loader's drawing, motion math, text timing, theme, reduced motion and lifecycle.
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `ls tests/js` shows no loader test.
**Failure paths:** Runs in node:vm with a fake DOM only.
**Criterion:** AC-016: The page cover shows the hand-drawn snail and the status text Checking page contents... in Patrick Hand.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### core/src/domain/enforcement_bridge/browser_guard/browser_discovery/mod.rs
**Purpose:** Mount the app classifier and the data-root scanner as one browser discovery group.
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `find core/src/domain/enforcement_bridge/browser_guard -maxdepth 1` shows 9 entries after adding the two discovery files, over the 8-entry cap.
**Failure paths:** None of its own; it only mounts and re-exports.
**Criterion:** AC-001: A pure classifier in core decides from an app's facts whether it is a browser.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### core/src/domain/enforcement_bridge/browser_guard/browser_discovery/browser_classifier.rs
**Purpose:** Decide from an app's facts whether it is a real browser, skipping Electron, CEF, nwjs, menu bar, system and Leko apps.
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `git grep -n "browser_discovery" core/src` shows no discovery module yet; the file moved here to keep browser_guard at 8 entries.
**Failure paths:** An app with missing facts is not a browser and the reason says why.
**Criterion:** AC-001: A pure classifier in core decides from an app's facts whether it is a browser.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### core/src/domain/enforcement_bridge/browser_guard/browser_discovery/data_root_scan.rs
**Purpose:** Find Chromium user-data folders under Application Support at depth 1 to 3.
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `git grep -n "browser_discovery" core/src` shows no discovery module yet; the file moved here to keep browser_guard at 8 entries.
**Failure paths:** An unreadable Local State is reported and skipped; symlinks and skip-listed folders are never entered.
**Criterion:** AC-004: The data-root scanner walks ~/Library/Application Support at depth 1 to 3 and accepts only real Chromium roots.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### glide/src/website_speed/safety_trees.rs
**Purpose:** Run the nsfw and streaming trees only when their packs are on.
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `rg -n "nsfw_overridable" glide/src` shows website_verdict.rs always ran both trees; website_verdict.rs is near the line cap.
**Failure paths:** With both packs off nothing is asked and the page is allowed.
**Criterion:** AC-012: When the nsfw or streaming pack is on, glide blocks pages in that tree, and when the pack is off its tree is not run.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### tests/js/fake-dom-recorder.mjs
**Purpose:** Fake DOM that records createElementNS, setAttribute and timers for the snail loader tests.
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `git ls-files tests/js` shows no shared fake DOM.
**Failure paths:** Unknown calls throw so a test never passes by accident.
**Criterion:** AC-016: The page cover shows the hand-drawn snail and the status text Checking page contents... in Patrick Hand.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/src/browser_guard/browser_setup/mod.rs
**Purpose:** Group browser discovery and host manifest install so the browser_guard folder stays at 8 entries.
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `find cli/src/browser_guard -maxdepth 1` shows 9 entries after adding browser_discovery.rs, over the 8-entry cap.
**Failure paths:** None of its own; it only mounts the two modules.
**Criterion:** AC-005: com.leko.enforcer.json is written atomically into NativeMessagingHosts/ of every root found.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/src/browser_guard/browser_setup/browser_discovery.rs
**Purpose:** Combine the seed list with classified regular running apps and rate-limit host manifest rescans (moved from browser_guard/).
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `git ls-files cli/src/browser_guard` shows the folder files before the move.
**Failure paths:** A rescan error is reported and retried later, never fatal to the guard tick.
**Criterion:** AC-003: Running browsers are the 16 seeded bundle ids plus any running app the classifier accepts, counted only when it is a regular GUI app.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

### cli/src/browser_guard/browser_setup/host_install.rs
**Purpose:** Write the native host manifest into every browser data root (moved from browser_guard/).
**Feature:** universal-browsers-zero-rules-snail
**Existing code checked:** `git ls-files cli/src/browser_guard` shows host_install.rs before the move.
**Failure paths:** A write error is reported and retried on the next repair, never fatal.
**Criterion:** AC-005: com.leko.enforcer.json is written atomically into NativeMessagingHosts/ of every root found.
**Split justification:** One job per file, kept apart from its neighbours in the same folder.

## Feature index entries

```json
{
  "universal-browsers-zero-rules-snail": [
    "src/blocker-extension/ui/snail-loader.js",
    "tests/js/snail-loader.test.mjs",
    "core/src/domain/enforcement_bridge/browser_guard/browser_discovery/mod.rs",
    "cli/src/browser_guard/browser_setup/mod.rs"
  ]
}
```
