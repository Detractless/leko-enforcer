# Contract: universal-browsers-zero-rules-snail

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.

## Goal
Leko finds and protects every real browser on the Mac with zero setup, including forks that are not on any list, while never touching desktop apps built on Electron or CEF, menu bar helpers, or macOS itself. With zero enabled rules nothing is blocked and the browser guard is off; adult content (nsfw) and streaming blocking become normal packs the user turns on by CLI or Maeve, protected by seals. The "Verifying page security" screen becomes a calm hand-drawn snail loader that matches the blocked page.

## Domains
Domains: cli, data, ui, web

## Acceptance criteria
- AC-001: A pure classifier in core decides from an app's facts (bundle id, path, LSUIElement, LSBackgroundOnly, http/https URL schemes, framework names, helper apps, XUL plus omni.ja) whether it is a browser: Chromium forks and Gecko browsers that register http and https count; apps under /System, com.apple.* (except the seeded Safari), com.leko.*, LSUIElement or LSBackgroundOnly apps, apps bundling Electron, Chromium Embedded or nwjs frameworks, and Gecko apps without http/https (Thunderbird, Zotero) never count.
  - evidence: cli/tests/website_rules/browser_discovery.rs "the_browser_classifier_finds_real_browsers_and_skips_desktop_and_system_apps"
  - breaker: VS Code, Discord, Slack, Spotify, a CEF app, Velja or Thunderbird is flagged as a browser, or an unlisted Chromium fork such as one shaped like ChatGPT.app (Codex Framework plus Codex Helper apps) is missed.
- AC-002: platform/macos reads those facts from a real .app folder (Info.plist in XML or binary form, Contents/Frameworks names, helper apps, XUL and omni.ja); a missing or broken Info.plist returns "not a browser" with a reason and never panics.
  - evidence: platform/macos/tests/bundle_facts.rs "bundle_facts_come_from_info_plist_and_frameworks_and_bad_bundles_are_skipped"
  - breaker: a binary Info.plist is read as empty so a browser is missed, or a broken bundle crashes the enforcer.
- AC-003: Running browsers are the 16 seeded bundle ids (fast path) plus any running app the classifier accepts, counted only when it is a regular GUI app (activation policy regular), with helpers folded into the main app; a headless or automation browser process with no regular app entry is never counted.
  - evidence: cli/tests/website_rules/browser_discovery.rs "running_browsers_include_unlisted_regular_apps_and_never_background_ones"
  - breaker: an unlisted browser stays invisible to the guard, or a headless Vivaldi started by a test tool gets warned and closed.
- AC-004: The data-root scanner walks ~/Library/Application Support at depth 1 to 3, skips the named big folders (MobileSync, Steam and the rest of the skip list), hidden folders, scoped_dir* temp profiles and symlinks, and accepts a folder only when its Local State is JSON with a "profile" object and it has a Default or "Profile *" folder; an unreadable Local State is reported and skipped; the known paths, including Firefox's Mozilla path, are always kept.
  - evidence: cli/tests/website_rules/browser_discovery.rs "chromium_data_roots_are_found_at_depth_1_to_3_and_junk_is_skipped"
  - breaker: a depth-3 root such as Google/Chrome is missed, an Electron app folder (Cursor, Claude) gets a manifest, a symlink loop hangs the scan, or one bad Local State stops the whole scan.
- AC-005: com.leko.enforcer.json is written atomically into NativeMessagingHosts/ of every root found (creating the folder when missing, leaving other files there untouched); a second run changes nothing; when the guard sees an unprotected running browser it rescans and re-provisions, at most once per new pid and at most once every 30 s.
  - evidence: cli/tests/website_rules/browser_status_cli.rs "host_manifests_follow_every_found_root_and_reprovision_is_rate_limited"
  - breaker: a new fork's root never gets a manifest so it can never beat, another app's host manifest is deleted, or the guard rescans the disk every tick.
- AC-006: leko-nmh accepts a heartbeat from any parent that resolves to a valid .app (walking to the outermost .app), with the bundle id checked to letters, digits, dots and dashes and at most 155 characters before it names a file; a parent that is not inside a .app, or a bad id, is rejected and nothing is written.
  - evidence: platform/macos/tests/native_host.rs "host_accepts_any_parent_browser_app_and_rejects_non_apps_and_bad_ids"
  - breaker: an unlisted browser's heartbeats are dropped so it is closed while protected, or an id with "/" or ".." writes outside the heartbeat folder.
- AC-007: `leko browser-status` names an unlisted browser by CFBundleDisplayName, then CFBundleName, then the .app file name, never by bundle id; `--json` adds the bundle id as its own field.
  - evidence: cli/tests/website_rules/browser_status_cli.rs "browser_status_names_unlisted_browsers_by_their_app_name"
  - breaker: the status shows "com.openai.codex" as the name, or crashes when the display name is missing.
- AC-008: Maeve's grace warning, close notice and status reply use the same app name for unlisted browsers and never read a bundle id aloud.
  - evidence: voice_rs/tests/website_rules_voice/browser_guard_voice.rs "maeve_names_unlisted_browsers_by_their_app_name"
  - breaker: Maeve says "com dot openai dot codex is not protected".
- AC-009: With zero enabled rules the daemon allows every page, including pages that match the nsfw and streaming trees, and returns without running the glide website check.
  - evidence: daemon/tests/policy_and_speech.rs "zero_enabled_rules_allow_every_page_without_running_glide"
  - breaker: an empty rules file still blocks a streaming or adult page, or still spends a glide call on every page.
- AC-010: nsfw and streaming are block packs that start off: `leko list-packs` shows them off on a fresh install, `leko enable-pack nsfw|streaming` and `disable-pack` work like any other pack, and running enable twice changes nothing.
  - evidence: cli/tests/website_rules/zero_rules_packs.rs "nsfw_and_streaming_start_off_and_turn_on_and_off_by_cli"
  - breaker: the CLI still refuses them as always on, or a second enable adds a duplicate pack rule.
- AC-011: Maeve turns the nsfw and streaming packs on and off by voice ("turn on adult content blocking", "block streaming") with a short plain reply.
  - evidence: voice_rs/tests/website_rules_voice/packs.rs "maeve_turns_nsfw_and_streaming_packs_on_and_off"
  - breaker: voice still treats them as hard core and refuses, or turns on the wrong pack.
- AC-012: When the nsfw or streaming pack is on, glide blocks pages in that tree, and no allow-pack ever exempts a page from either; when the pack is off its tree is not run.
  - evidence: glide/tests/website_speed/nsfw_streaming_packs.rs "enabled_nsfw_and_streaming_block_and_allow_packs_never_override_them"
  - breaker: an education allow-pack lets an adult page through, or the streaming tree still blocks while its pack is off.
- AC-013: A seal on the nsfw or streaming pack stops `disable-pack`, the voice off phrase and a rules edit from turning it off until the seal ends; other packs keep today's no-seal behaviour.
  - evidence: core/tests/native_seals.rs "a_sealed_nsfw_or_streaming_pack_cannot_be_turned_off"
  - breaker: `leko disable-pack nsfw` succeeds during an active seal.
- AC-014: GET /policy reads blocked and allow-only sites from the real rule shapes (sites, allowed_sites, allowed_topics) and returns blocked as an array of {domain, rule_id, rule_title, mechanic} that background.js already iterates; an old rules.json still loads, and a rule kind it does not know is skipped, not fatal.
  - evidence: daemon/tests/policy_and_speech.rs "policy_lists_blocked_and_allow_only_sites_from_real_rule_shapes"
  - breaker: blocked stays empty as it is today, or it stays a map the extension cannot loop over.
- AC-015: The browser guard is off with zero enabled rules (and with only the nsfw and streaming packs off), and turns on as soon as any website rule or the nsfw or streaming pack is on.
  - evidence: cli/tests/website_rules/zero_rules_packs.rs "zero_rules_disarm_the_guard_and_an_enabled_nsfw_pack_arms_it"
  - breaker: an empty rules file still closes browsers, or turning on nsfw leaves the guard off.
- AC-016: The page cover shows the hand-drawn snail (exact frame, ground, body, eye, antennae, shell, spiral and smoke paths from the user's spec) and the status text "Checking page contents..." in Patrick Hand; the words "Verifying page security" and "Verifying updated route" appear nowhere in the extension; no inline script, eval, or HTML string parsing is used.
  - evidence: tests/js/snail-loader.test.mjs "the cover shows the snail and status text instead of the security message"
  - breaker: the remount path or the route-change path still shows the old text, or the SVG is built from an HTML string.
- AC-017: The snail keeps a constant pace (scroll += dt * 52, span 210, 3 ground marks), smoke puffs spawn every 19.0 scroll units at x -26.5, y 10.6 from a pool of 5 nodes, live 1.25 s, follow wx = birthX - traveled * 0.72 - lifeU * 5.0 and scale = 0.36 + 1.42 * lifeU^0.72, drift up and fade over lifeU 0.45 to 1.0; dt is capped so a hidden tab does not jump.
  - evidence: tests/js/snail-loader.test.mjs "the snail moves at a constant pace and the smoke trail follows the spec"
  - breaker: the speed eases or pauses, a sixth puff node is created, or a puff never fades.
- AC-018: The snail and text fade in only after 110 ms (the opaque cover itself is instant); the text changes about every 1.1 s with a fade of about 190 ms through "Reading page details...", "Checking your rules...", "Almost ready..." and stays on the last line; no progress dots; a check that ends before 110 ms never paints the snail.
  - evidence: tests/js/snail-loader.test.mjs "status lines change every 1.1 s after a 110 ms delay and fast checks never flash"
  - breaker: a fast page flashes the snail, the lines loop or skip, or dots are shown.
- AC-019: Colours use the blocked.css tokens (#111111 dark, #F5F5F3 light under prefers-color-scheme: light, with --page-bg and --ink-primary, --ink-secondary, --ink-muted); prefers-reduced-motion: reduce shows one still frame with no animation loop; the drawing scales with the window and the text stays readable from 320 px wide to 4K; if the font cannot load, a handwriting fallback is used.
  - evidence: tests/js/snail-loader.test.mjs "the loader follows the theme tokens, reduced motion and any screen size"
  - breaker: light mode shows a black cover, reduced motion still animates, or the snail overflows a phone-width window.
- AC-020: The animation loop stops and its nodes go away when the page is lifted or blocked; a remount never creates a second loader or loop.
  - evidence: tests/js/snail-loader.test.mjs "the loader stops when the page is lifted or blocked and never mounts twice"
  - breaker: every allowed page keeps a hidden animation frame running, or two snails stack on a route change.
- AC-021: The only changes under src/blocker-extension/ are the new snail-loader.js and edits to inspection_curtain.js, content.js and manifest.json; the protected-path digests and counts in cli/tests/guardrails.rs and core/tests/native_shape.rs and the allow-lists in glide, voice_rs and daemon guardrails are updated for exactly those files; nothing changes under glide/src/msi/ or ~/Projects/msi-kroko-stt; every touched code file stays at or under 350 lines and no folder goes over 8 code files.
  - evidence: cli/tests/guardrails.rs "shape_limits_protected_paths_and_fixed_flags_hold"
  - breaker: another extension file changes quietly, the digest is updated to cover unrelated edits, or the work touches the Speed Lab's engine paths.

## Checklist coverage
- CLI-1 -> criterion:AC-007
- CLI-2 -> criterion:AC-007
- CLI-3 -> criterion:AC-010
- DATA-1 -> criterion:AC-005
- DATA-2 -> criterion:AC-004
- DATA-3 -> criterion:AC-014
- UI-1 -> criterion:AC-018
- UI-2 -> out-of-scope: the loader has no buttons or inputs, and it never takes keyboard focus from the page
- UI-3 -> criterion:AC-019
- WEB-1 -> criterion:AC-018
- WEB-2 -> criterion:AC-006
- WEB-3 -> criterion:AC-020

## Edge cases
- an app has no Info.plist or a broken one -> AC-002
- a symlink loop or a huge folder inside Application Support -> AC-004
- a Local State file that is not valid JSON -> AC-004
- two copies of Vivaldi with the same bundle id (/Applications and ~/Applications) -> AC-003
- a headless Vivaldi or automation browser running in the background -> AC-003
- a bundle id with odd characters reaches the native host -> AC-006
- a browser has no display name in its Info.plist -> AC-007
- the rules file has only the nsfw pack, sealed, and the user tries to turn it off -> AC-013
- the page check finishes in under 110 ms -> AC-018
- the user has reduced motion turned on -> AC-019
- a route change remounts the cover while the snail is already running -> AC-020
- a purpose-built fake app spoofs a heartbeat for another browser -> out-of-scope: needs code-signing checks; the parent .app is already taken from the OS, not the message
- a Gecko fork that keeps its own NativeMessagingHosts folder outside the Mozilla path -> out-of-scope: only Chromium roots are scanned; the Mozilla path stays the known Firefox path

## Out of scope
- Any hard AI model speed limit, and any change under glide/src/msi/ or ~/Projects/msi-kroko-stt.
- A Leko extension for Safari, and telling browser profiles apart.
- Code-signing checks against spoofed heartbeats from purpose-built fake apps.
- Turning nsfw or streaming on automatically for existing installs.
- Changing what the nsfw and streaming trees match.
- Windows and Android browser discovery.

## Decisions
- The classifier is a pure core function over an AppFacts struct, and platform/macos fills AppFacts through NSBundle | testable without real apps, and no plist crate is in Cargo.lock | REVERSIBLE
- ChatGPT.app (com.openai.codex, Codex Framework with helper apps and http/https) counts as a browser | it is a full Chromium browser that can open any site | REVERSIBLE
- Only regular GUI apps count as running browsers | headless and automation runs are never closed | REVERSIBLE
- Manifests are also written into leftover or CEF roots that pass the Local State test | an extra manifest is harmless, a missed one is a bypass | REVERSIBLE
- Rescan at most once per new unprotected pid and at most every 30 s | keeps the guard tick cheap | REVERSIBLE
- nsfw and streaming become pack rules (pack-nsfw, pack-streaming) and the daemon gates the glide website call on them | reuses pack storage, CLI and voice paths | REVERSIBLE
- Allow-packs never override nsfw or streaming | matches today's behaviour and the user's request | REVERSIBLE
- Seals apply to the nsfw and streaming pack rules only | the user asked for those two; other packs stay as they are | REVERSIBLE
- No migration turns nsfw or streaming on for existing installs | the user asked for both to start off | REVERSIBLE
- The snail lives in a new src/blocker-extension/snail-loader.js content script loaded before inspection_curtain.js, drawn with createElementNS into the existing closed shadow root and styled through a style element | MV3 CSP safe with no inline script; dashed name follows the layout rule | REVERSIBLE
- The font loads with the FontFace API from chrome.runtime.getURL("ui/patrick-hand-regular.woff2") | @font-face inside a shadow root is ignored by Chrome; the woff2 is already web accessible | REVERSIBLE
- The status text stays on "Almost ready..." instead of looping | looping text reads like a stuck check | REVERSIBLE
- New tests go in cli/tests/website_rules/, glide/tests/website_speed/, platform/macos/tests/ and tests/js/ | core/tests, glide/tests and voice_rs/tests are at 8 files, and browser_guard_decisions.rs is at 339 lines | REVERSIBLE
