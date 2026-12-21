# F5 pomodoro-restart-seal-and-adapters: decisions

Contract draft: `pomodoro-restart-seal-and-adapters.md` (15 criteria, Domains: cli, data, web). No code changed on main.
Reply "approve all" to take every recommended answer, or name the number you want changed.

## What the probe found
- **Restart Seal does not exist.** `core/tests/native_vocabulary.rs` bans the word `RestartSeal` (and `PomodoroSchedule`) in `core/src`, and `USER_VOCABULARY.md` marks both `[PLANNED]`. `boot_id()` already reads `kern.bootsessionuuid`, and F4's `UnsealRequest` already stores the boot, so the proof needs no new storage. If the read fails, `boot_id()` returns the literal `unknown-boot`. Two failed reads would then look like the same boot, so this must fail closed.
- **Pomodoro does not exist.** `TimeBasedSchedule` has only always-on, one-time and routine. Every "is it active now" check (enforcer, daemon policy, daemon evaluate, `check-status`, usage tracker) goes through `is_time_active`. So one new arm there reaches all of them. The daemon cache key is built from the active rules, so a phase change already changes the key.
- **Site adapters live only in the extension** (YouTube, Reddit and Google JSON selectors). The daemon has no site logic. The extension already sends evaluate again on every SPA route change (`pushState`, `popstate`, `yt-navigate-start`), so pure Rust in the daemon is enough. **No extension change is needed.**
- **Bug found:** a site entry like `youtube.com/shorts` is cut to `youtube.com`, so today it blocks all of YouTube.
- **Cache gap:** the daemon cache key leaves out the URL path. A `/shorts` page with the same title and facts as a `/watch` page reuses its verdict.
- **Side note, no change:** when html is sent (always), the daemon builds the Facts Blob from html and ignores the extension adapters' text. That stays as it is.

## Decisions (recommended answer first)
1. **Restart proof:** a changed boot id plus uptime under 24 h. The boot id is `kern.bootsessionuuid`, with `kern.boottime` as the fallback. An unreadable boot never unlocks. Restarting Leko or changing the clock does nothing.
2. **Request first:** a restart seal opens only after a reboot that follows `leko request-unseal RULE` or Maeve's "start unlock for RULE". This stops any old reboot from opening it.
3. **Pomodoro storage:** `started_at` sits in the rule's schedule in rules.json. Starting a session is a tighten and needs no proof. Stopping early or editing the minutes is a weaken, so the seal applies.
4. **Pomodoro limits:** work 5 to 180 min, break 1 to 60, cycles 1 to 12. A session runs N work blocks with breaks between them. The rule is idle before the start and idle again when finished.
5. **Pomodoro clock:** the wall clock, like every other schedule. A clock-proof schedule for all types is a later contract.
6. **New commands:** `leko start-pomodoro --id RULE` and Maeve's "start pomodoro for RULE". `check-status` shows the phase and the minutes left. Creating these rules by voice is left out.
7. **Site routes:** pure Rust, in a new `daemon/src/site_routes/` folder, for YouTube, Reddit and X only. `src/blocker-extension/` stays untouched.
8. **Section entries:** a site entry with a path blocks only that section. The check runs in `/api/evaluate` before GLiDE, and the entry is left out of the `/api/policy` domain list. This fixes the `youtube.com/shorts` bug.
9. **Facts Blob:** byte-identical. The route goes only into the cache key, never into the Facts Blob or the GLiDE input. Golden strings from `main` prove it.
10. **Earned passes:** they lift Pomodoro rules and section entries the same way they lift any rule (matches F4).
11. **Test locations and close command:** tests go in new files or subfolders, because the top test folders are full. Close with the same Rust test command as F4, after a warm-up build, since the check gives up after 120 s on a cold build.
