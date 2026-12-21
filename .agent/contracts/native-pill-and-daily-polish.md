# Contract: native-pill-and-daily-polish

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
`leko-pill` is redrawn in pure offline Rust with AppKit, Core Animation and Core Graphics, with no WebView and no WebKit helper processes, and keeps every pill state, the reply card, the monochrome palette, move mode and push-to-talk. A long push-to-talk hold, a lost mouse-up or a crashed voice turn never leaves the pill stuck.

## Domains
Domains: ui

## Acceptance criteria
- AC-001: `leko-pill` builds with `cargo build --release --offline`, `ui/Cargo.toml` has no `wry` or `tao`, the binary links no WebKit framework, and a running pill starts no `com.apple.WebKit` helper process.
  - evidence: tests/ui/native/pill-native.test.mjs "the pill starts with no WebView and no WebKit helpers"
  - breaker: wry or WebKit is still linked, or a WebKit GPU, WebContent or Networking helper starts with the pill.
- AC-002: After 10 seconds idle, the pill's `phys_footprint` (pill plus any child process) is at most 12 MB, and at most 14 MB after a 20 line reply card was shown and closed. Today it is about 47 MB with its WebKit helpers.
  - evidence: tests/ui/native/pill-native.test.mjs "idle memory stays at or under 12 MB and returns after a reply card"
  - breaker: the native pill still costs WebView level memory, or the reply card leaks layers or text that are never freed.
- AC-003: The pill reads the same JSON lines from `leko-voice` as today (`state`, `audio_level`, `reply_card`, `draft`, `reset`, `card_dismiss`) and sends the same events (`ptt_start`, `ptt_end`, `ptt_cancel`, `stop`, `hover_on`, `hover_off`, `check`). An unknown or broken line is ignored, and the pill exits cleanly when its input closes.
  - evidence: tests/ui/native/pill-native-bridge.test.mjs "the native pill speaks the same message protocol as the web pill"
  - breaker: a message name or field changes, a bad line crashes the pill, or the pill keeps running after `leko-voice` exits.
- AC-004: Each state draws as today: idle 54x16 and 72x24 on hover, quiet timer as mm:ss, listening and held with 7 bars, thinking 82x28 with dots, speaking with 7 bars that follow `audio_level`, stopped for 1.2 s, error for 2.2 s and blocked for 2.2 s, each then back to idle.
  - evidence: tests/ui/native/pill-native-states.test.mjs "every pill state has the same size, marks and timing as the web pill"
  - breaker: a state has the wrong size or bar count, the bars ignore the audio level, or a timed state never returns to idle.
- AC-005: The palette is monochrome in light and dark: every drawn pixel has equal red, green and blue. A theme change in settings reaches the running pill within 2 seconds.
  - evidence: tests/ui/native/pill-native-states.test.mjs "light and dark palettes are pure gray and follow the settings file"
  - breaker: a colored pixel appears, or a theme change needs a restart.
- AC-006: The reply card reveals words with the same timings as today, shows a Markdown table as aligned columns, wraps long text and scrolls when taller than the screen so nothing is cut off at the smallest or largest screen, and closes with the X, Escape or an outside click. Hover pauses the 4 s, 2 s and 6 s collapse timers. An empty reply shows no card.
  - evidence: tests/ui/native/pill-native-card.test.mjs "the reply card reveals, lays out tables and closes like the web card"
  - breaker: word timing drifts, a table loses its columns, text is clipped, Escape does nothing, or an empty card opens.
- AC-007: Move mode works as today: right click toggles it, arrow keys move the pill by one step, dragging moves it, the position is saved and restored after a restart, and a saved spot that is now off screen is pulled back onto the visible screen.
  - evidence: tests/ui/native/pill-native-input.test.mjs "move mode, arrow keys and drag move and save the pill"
  - breaker: arrows do nothing, the position is lost on restart, or the pill opens off screen after a display change.
- AC-008: Clicks pass through the clear area around the pill, and hover over the pill sends `hover_on` and `hover_off` once each.
  - evidence: tests/ui/native/pill-native-input.test.mjs "clicks pass through the clear area and hover is reported once"
  - breaker: the pill blocks clicks on apps behind it, or hover events repeat or go missing.
- AC-009: Pressing the pill sends `ptt_start`. Release after 200 ms or less sends `ptt_cancel`, a longer hold sends `ptt_end`, a click while thinking or speaking sends `stop`, and the global push-to-talk key does the same as the mouse.
  - evidence: tests/ui/native/pill-native-input.test.mjs "press, hold, click and the hotkey send the same push to talk events"
  - breaker: a short tap starts a turn, a long hold is cancelled, or the hotkey path differs from the mouse path.
- AC-010: A long hold never sticks. A scripted 150 second hold ends with `ptt_end` and the pill returns to idle after the reply. If the mouse button is up but no mouse-up arrived, the pill ends the hold within 500 ms. A hold reaches its cap of 5 minutes and ends on its own.
  - evidence: tests/ui/native/pill-native-input.test.mjs "a long hold or a lost mouse up never leaves the pill stuck"
  - breaker: the pill stays in held after a lost mouse-up, ignores `idle` from voice forever, or a 2 minute hold never returns to idle.
- AC-011: A voice turn that panics sends `error` and the pill is idle again within 2.2 s. A `thinking` state with no new message for 60 s becomes `error` and then idle.
  - evidence: voice_rs/tests/turn_watchdog/main.rs "a panicking or silent turn returns the pill to idle"
  - breaker: a panic in the turn thread leaves the pill thinking forever with no event.
- AC-012: Every code file is at most 350 lines, every folder has at most 8 code files, `src/blocker-extension/` and `glide/src/msi/` are unchanged, the protected digest is unchanged, and new on-screen or spoken text has no em or en dashes.
  - evidence: cli/tests/guardrails.rs "native_pill_keeps_protected_paths_and_layout_rules"
  - breaker: a protected file changes, a ninth code file lands in a folder, or a long dash appears in new text.

## Checklist coverage
- UI-1 -> criterion:AC-004
- UI-2 -> criterion:AC-007
- UI-3 -> criterion:AC-006

## Edge cases
- The screen locks or the app switches during a hold, so no mouse-up arrives -> AC-010
- `leko-voice` panics in the middle of a turn -> AC-011
- A reply card with zero words, or one taller than the screen -> AC-006
- A saved pill position on a display that was unplugged -> AC-007
- A broken JSON line from `leko-voice`, or its input closing -> AC-003
- A hold longer than the 5 minute cap -> AC-010
- The settings file is missing or unreadable when the theme is read -> AC-005
- A second pill instance starts while one runs -> out-of-scope: launchd starts one pill today; single-instance locking is unchanged.

## Out of scope
- The Gardener blocked page scene (`src/blocker-extension/`): its own small contract, because it needs a protected digest update.
- The tuner page (`ui/src/web/tuner.*`): retired from the live pill; a dev tuner can come back as its own tool.
- Any change to `glide/src/msi/`, `~/Projects/msi-kroko-stt`, the Facts Blob, or any AI model-speed gate (the Speed Lab owns model speed).
- Any change to how `leko-voice` records, transcribes or speaks, apart from the turn watchdog.

## Decisions
- Native stack is objc2 0.6 with objc2-app-kit, objc2-quartz-core, objc2-core-graphics and objc2-core-text 0.3, all already in the offline cargo cache | no WebView, nothing to download, one objc2 version | REVERSIBLE
- Full parity in one contract, including the reply card and tables | a half native pill would keep the WebView cost | REVERSIBLE
- Memory gate is 12 MB idle, 3 to 8 MB is a goal, not a gate | the AppKit floor is a guess until measured | REVERSIBLE
- The JSON line protocol stays as it is | `leko-voice` needs no change beyond the watchdog | REVERSIBLE
- Lost mouse-up is caught by checking the real button state every 250 ms, and a hold is capped at 5 minutes | fixes the stuck hold without cutting off long dictation | REVERSIBLE
- The turn thread catches panics and sends `error`; the pill turns a 60 s silent `thinking` into `error` | both sides recover without a restart | REVERSIBLE
- The web pill files are removed and `tests/ui` file checks are updated; the old binary is backed up for a one command rollback | no dead code, safe switch back | REVERSIBLE
- New native code goes in `ui/src/native/` and new tests in `tests/ui/native/` and `voice_rs/tests/turn_watchdog/` | keeps every folder at 8 code files or fewer | REVERSIBLE
- Close with `done --run "cargo test --release --offline -p leko-pill -p leko-voice -p leko-cli"` plus the `tests/ui` runner after a warm-up build | the check gives up after 120 s on a cold build | REVERSIBLE
