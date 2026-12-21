# F6 native-pill-and-daily-polish: decisions

Contract draft: `native-pill-and-daily-polish.md` (12 criteria, Domains: ui). No code changed on main.
Reply "approve all" to take every recommended answer, or name the number you want changed.

## What the probe found
- **The pill is a WebView today.** `ui/src/main.rs` puts a wry WebView in an NSPanel and loads `pill.html`, `pill.css`, `pill.js`, `tokens.css` and `card.css`.
- **Measured live, idle, just after restart:** `leko-pill` 17 MB `phys_footprint` (65 MB RSS). Its 3 WebKit helpers add 14 MB (GPU), 11 MB (WebContent) and 5 MB (Networking). **Total about 47 MB, 133 MB RSS.** For comparison: `leko-daemon` 5.4 MB, `leko enforce` 10 MB, `leko-voice` 6.4 MB.
- **Everything needed is offline:** objc2 0.6, objc2-app-kit, objc2-quartz-core, objc2-core-graphics and objc2-core-text 0.3 are in the cargo cache.
- **Features to keep:** 9 states, reply card with word reveal and tables, light and dark gray palette, move mode (right click, arrows, drag, saved spot), click-through, hover events, push-to-talk by mouse and hotkey, quiet timer, settings hot reload.
- **3 to 8 MB:** reachable for the pill alone is a guess. An AppKit panel with a few layers usually idles near 6 to 10 MB. The hard part is the reply card text, not the bars.
- **Stuck 2 minute hold, found in code (trigger is a guess):**
  - No hold limit exists, and every voice timeout ends in an error, which the pill clears.
  - The real stuck paths are in `pill.js`. If a mouse-up is lost, the pill stays "held" and ignores every `idle` from voice. A stop press with a lost mouse-up does the same.
  - A panic in the voice turn thread sends no event at all, so the pill stays "thinking" forever.
- **Gardener scene:** the recall note says the turn-around and body fix was never delivered. It lives in `src/blocker-extension/ui/scenes.js` and `blocked.html`. Changing it breaks 3 guards on purpose: the protected digest, the F5 path check and a JS caption test.

## Decisions (recommended answer first)
1. **Split:** F6a is this contract (native pill plus the stuck hold fix). The Gardener scene becomes its own small contract, F6b `gardener-blocked-scene`. It must update the protected digest openly. Keeping it apart means this contract never touches a protected path.
2. **Native stack:** objc2 0.6 with AppKit, Core Animation, Core Graphics and Core Text. Drop wry and tao.
3. **Memory gate:** 12 MB idle total, and 14 MB after a reply card. Treat 3 to 8 MB as a goal, not a gate, until the first native build is measured. This is a memory gate, not a model-speed gate.
4. **Full parity in one go:** this includes the reply card with tables shown as aligned columns. A half native pill would keep the WebView cost.
5. **Tuner page:** retire it from the live pill. It can come back later as a separate dev tool.
6. **Message protocol unchanged:** `leko-voice` changes only to add the turn watchdog.
7. **Stuck hold fix:**
   - Check the real mouse button state every 250 ms.
   - Cap a hold at 5 minutes, so long dictation still works.
   - A panic in a voice turn sends `error`.
   - 60 seconds of silent `thinking` turns into `error`, then idle.
8. **Switch-over:** remove the web pill files and update the `tests/ui` file checks. Back up the old pill binary, swap the new one in safely and restart only `com.leko.pill`.
9. **Layout and close command:**
   - New code goes in `ui/src/native/`. New tests go in `tests/ui/native/` and `voice_rs/tests/turn_watchdog/`.
   - Close with the Rust tests plus the `tests/ui` runner, after a warm-up build.
