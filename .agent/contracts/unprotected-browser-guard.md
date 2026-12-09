# Contract: unprotected-browser-guard

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.

## Goal
Leko knows for sure which running browser has the Leko extension live, through a timestamped heartbeat sent over native messaging and tied to the browser process itself. While website blocking is armed, Maeve calmly warns about any browser with no fresh heartbeat, counts down, and then closes it, without ever touching macOS system apps, Leko itself, or a browser whose heartbeat is healthy. The user can check browser protection and repair it by voice or CLI with no manual Terminal steps.

## Domains
Domains: cli, data

## Acceptance criteria
- AC-001: The native messaging host (platform/macos/src/bin/leko-nmh.rs) stops echoing and records a heartbeat only when the caller origin equals the pinned Leko extension id and the message is a well-formed heartbeat (seq, sent_at, extension_version, incognito_allowed); the browser identity comes from the host's parent process bundle id, never from the message, and the reply is {"ok":true,"seq":N}.
  - evidence: platform/macos/tests/native_host.rs "host_records_heartbeats_under_the_parent_browser_and_rejects_forged_ones"
  - breaker: a message that claims to be from Chrome is recorded for Chrome while it came from Safari, a wrong extension origin is accepted, or the host still echoes frames back.
- AC-002: Each browser's heartbeat is saved atomically in its own file under ~/Library/Application Support/Leko/browser-heartbeats/, so two browsers beating at once never lose each other's record; a missing, empty or corrupt heartbeat file counts as unprotected for that browser, is reported, and is never overwritten by the reader.
  - evidence: cli/tests/website_rules/browser_guard_decisions.rs "heartbeat_files_are_atomic_per_browser_and_bad_ones_count_as_unprotected"
  - breaker: a half-written file crashes the enforcer, a corrupt file makes a browser look protected, or one browser's write wipes another's record.
- AC-003: The extension opens one native port to com.leko.enforcer, sends a heartbeat every 5 s while connected, and reconnects with backoff after a disconnect; manifest.json gains only the nativeMessaging permission and a pinned key, and the existing JS tests in tests/js still pass.
  - evidence: tests/js/extension-heartbeat.test.mjs "extension sends a heartbeat every 5 s and reconnects after a disconnect"
  - breaker: the extension beats once and stops, never reconnects after the host restarts, or the manifest edit drops an existing permission.
- AC-004: A browser counts as protected only when its newest heartbeat came from the pinned extension, reports incognito access allowed, and is at most 15 s old by the enforcer's clock; a heartbeat stamped more than 2 s in the future counts as stale.
  - evidence: cli/tests/website_rules/browser_guard_decisions.rs "a_browser_is_protected_only_with_a_fresh_heartbeat_from_the_pinned_extension"
  - breaker: an hour-old heartbeat, a future-dated heartbeat, or one from an extension without incognito access keeps a browser marked protected.
- AC-005: Running browsers come from the macOS running-app list matched by exact bundle id against one known-browser list (Safari, Chrome, Chromium, Brave, Arc, Edge, Opera, Opera GX, Vivaldi, Firefox, Firefox Developer Edition, Zen, Orion, DuckDuckGo, Tor Browser, SigmaOS), not from the heartbeat files, with helper processes folded into their main app.
  - evidence: cli/tests/website_rules/browser_guard_decisions.rs "running_browsers_come_from_the_os_app_list_not_from_heartbeats"
  - breaker: a browser that never sent a heartbeat stays invisible, which is today's behaviour, or a helper process is judged as its own browser.
- AC-006: The guard is armed whenever any enabled website rule is enforced right now (SpecificWebsites, AllowOnlyWebsites, TopicDetectedWebsites including policy packs and custom website rules) and also by hard safety alone, so it stays armed with an empty rules file.
  - evidence: cli/tests/website_rules/browser_guard_decisions.rs "the_guard_is_armed_by_any_website_rule_and_by_hard_safety_alone"
  - breaker: a custom website rule or a policy pack does not arm the guard, or deleting every rule disarms it while adult content filtering is still meant to be on.
- AC-007: When an armed guard sees an unprotected browser, it emits one grace warning and starts a 30 s countdown; a fresh heartbeat during the countdown cancels it with no close; if the browser is still unprotected when the countdown ends, it is closed and a close notice is emitted.
  - evidence: cli/tests/website_rules/browser_guard_decisions.rs "an_unprotected_browser_is_warned_once_then_closed_after_30_s_and_a_heartbeat_cancels_it"
  - breaker: the warning repeats every tick, a browser is closed before 30 s, or a heartbeat that arrives in time does not stop the close.
- AC-008: Closing asks the app to quit, then force-quits it after 5 s if it is still running, and checks the bundle id of the pid again right before each step, so a reused pid of another app is never touched.
  - evidence: cli/tests/website_rules/browser_guard_decisions.rs "close_asks_to_quit_then_force_quits_after_5_s_and_rechecks_identity"
  - breaker: a browser that shows a quit dialog stays open forever, or a pid reused by another app gets killed.
- AC-009: Finder, Dock, loginwindow, SystemUIServer, every Leko binary and bundle (leko, leko-daemon, leko-voice, leko-pill, leko-nmh), the enforcer's own pid, any app with no bundle id, and every app not on the browser list are never warned about or closed, matched by exact bundle id rather than by substring.
  - evidence: cli/tests/website_rules/browser_guard_decisions.rs "system_apps_leko_itself_and_non_browsers_are_never_closed"
  - breaker: the guard closes the Leko pill, or an app named like a browser but with another bundle id is closed.
- AC-010: A healthy browser is never falsely warned or closed: a browser launched less than 20 s ago gets startup grace, and after a sleep or wake or any clock jump of more than 30 s every countdown resets and every browser gets a fresh 20 s window.
  - evidence: cli/tests/website_rules/browser_guard_decisions.rs "startup_and_wake_grace_never_close_a_healthy_browser"
  - breaker: opening the lid after a night closes every browser before its extension can reconnect, or a browser is warned in its first second.
- AC-011: Each countdown start is saved atomically, so an enforcer restart in the middle of a countdown resumes the time left instead of starting over; a missing or corrupt state file starts a fresh 30 s countdown and never closes at once.
  - evidence: cli/tests/website_rules/browser_guard_decisions.rs "an_enforcer_restart_resumes_the_countdown_instead_of_resetting_it"
  - breaker: killing the enforcer every 25 s keeps an unprotected browser open forever, or a corrupt state file closes a browser with no warning.
- AC-012: Maeve speaks the grace warning and the close notice from the guard's event file, each at most 2 sentences and 25 words, plain English, with no em dash, en dash or snake_case id, for example "Safari is not protected by Leko. It will close in 30 seconds unless the Leko extension is on."
  - evidence: voice_rs/tests/website_rules_voice/browser_guard_voice.rs "maeve_speaks_a_short_grace_warning_and_close_notice"
  - breaker: Maeve stays silent before a browser closes, reads a bundle id aloud, or speaks a long technical line.
- AC-013: Asking Maeve "is my browser protected" or "browser protection status" gives a short spoken answer naming each running browser as protected or not, matched as whole words, from the same status the enforcer uses.
  - evidence: voice_rs/tests/website_rules_voice/browser_guard_voice.rs "voice_reports_browser_protection_status_briefly"
  - breaker: voice says a browser is protected while the enforcer is counting down to close it, or "protected" inside another word triggers the status reply.
- AC-014: `leko browser-status [--json]` lists each running known browser as Protected, Unprotected, Starting up, or Closing in N s, with its last heartbeat age; results go to stdout with exit 0, and a wrong flag prints a usage line to stderr and exits non-zero.
  - evidence: cli/tests/website_rules/browser_status_cli.rs "browser_status_lists_each_browser_and_rejects_bad_arguments"
  - breaker: the command crashes with no browsers running, prints errors to stdout, or exits 0 on a bad flag.
- AC-015: Recovery needs no Terminal: `leko agent install`, every enforcer start, and the voice phrase "fix browser protection" write the native host manifest for every installed supported browser (Chrome, Chromium, Brave, Edge, Arc, Vivaldi, Opera, Firefox) pointing at ~/bin/leko-nmh with the pinned extension id; running repair twice changes nothing and says what it did.
  - evidence: cli/tests/website_rules/browser_status_cli.rs "host_manifests_are_repaired_for_every_installed_browser_and_repair_is_idempotent"
  - breaker: Brave or Arc never gets a manifest so its extension can never beat, or a second repair duplicates or corrupts a manifest.
- AC-016: The installed enforcer LaunchAgent turns the browser guard on (it passes the heartbeat folder and the guard event file), so the guard runs in the real setup and not only in tests.
  - evidence: cli/tests/website_rules/browser_status_cli.rs "the_enforcer_launch_agent_turns_the_browser_guard_on"
  - breaker: the plist still omits the heartbeat flag, so browser judging stays inert after install, as it is today.
- AC-017: The only changes under src/blocker-extension/ are the heartbeat in background.js and the nativeMessaging permission and key in manifest.json; the protected-path digests in cli/tests/guardrails.rs and core/tests/native_shape.rs are updated to the approved new value in the same change; nothing changes under glide/src/msi/ or ~/Projects/msi-kroko-stt; every touched code file stays at or under 350 lines and no folder goes over 8 code files.
  - evidence: cli/tests/guardrails.rs "shape_limits_protected_paths_and_fixed_flags_hold"
  - breaker: other extension files change quietly, the digest is updated to cover unrelated edits, or the work touches the Speed Lab's engine paths.

## Checklist coverage
- CLI-1 -> criterion:AC-014
- CLI-2 -> criterion:AC-014
- CLI-3 -> criterion:AC-015
- DATA-1 -> criterion:AC-002
- DATA-2 -> criterion:AC-002
- DATA-3 -> criterion:AC-011

## Edge cases
- a heartbeat file is missing, empty or half-written -> AC-002
- two browsers' hosts write heartbeats at the same moment -> AC-002
- a message claims to come from a different browser or extension -> AC-001
- the Mac wakes from sleep and every heartbeat is stale -> AC-010
- a browser was opened 2 s ago and its extension has not connected yet -> AC-010
- the enforcer restarts in the middle of a countdown -> AC-011
- the browser shows a "leave site?" dialog and ignores the quit request -> AC-008
- the pid of a closing browser is reused by another app -> AC-008
- the extension is on in one Chrome profile but not in another open profile -> out-of-scope: the OS sees one Chrome process tree, so profiles cannot be told apart from outside the browser
- a browser not on the known list (a new or renamed fork) -> out-of-scope: only listed bundle ids are judged; the list is one constant that is easy to extend

## Out of scope
- A Leko extension for Safari (Safari stays unprotected while the guard is armed).
- Telling browser profiles apart, and judging browsers that are not on the known list.
- Any hard AI model speed limit, and any change under glide/src/msi/ or ~/Projects/msi-kroko-stt.
- A voice or CLI switch that turns the guard off.
- Windows and Android browser guards.

## Decisions
- The heartbeat travels over native messaging, and the host writes per-browser files that the enforcer reads | the parent process gives a browser identity that an HTTP call cannot prove | REVERSIBLE
- The enforcer owns the guard and reuses core's enforcement_bridge states (Missing, Disabled, Detached, Healthy) | it already lists apps, closes apps and protects system apps | REVERSIBLE
- Timings: 5 s heartbeat, 15 s freshness, 20 s startup and wake grace, 30 s countdown, 5 s before force-quit | long enough for a slow extension start, short enough to stop a bypass | REVERSIBLE
- Safari counts as unprotected because no Leko Safari extension exists | otherwise Safari is a one-click way around every website rule | REVERSIBLE
- Hard safety arms the guard, so it is always armed | matches the user's list of website blocking that must be protected | REVERSIBLE
- An extension without incognito access counts as unprotected | otherwise a private window gets around every rule | REVERSIBLE
- The extension id is pinned with a key in manifest.json | native host manifests need one fixed id for allowed_origins | REVERSIBLE
- Guard events reach Maeve through a separate atomic event file that voice_rs polls, not the daemon's block-handoff.json | two writers on one consumed file could drop a warning | REVERSIBLE
- Guard tests live in cli/tests/website_rules/ and voice_rs/tests/website_rules_voice/, and core/src/domain/enforcement_bridge.rs becomes enforcement_bridge/ with mod.rs | cli/tests, core/tests and core/src/domain are each at 8 entries already | REVERSIBLE
