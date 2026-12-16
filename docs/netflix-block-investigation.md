# Why Netflix was not blocked (Dec 16, 2026)

## Short answer

The Netflix rule `rule-009` ("No_TV") is a **1-minute-a-day time limit**, not a full block
(`"usage_based": {"kind": "time_limit", "minutes": 1, "period": "daily"}`). Leko only blocks
Netflix after the day's minute is used up. At 10:32 the rule counter showed **31 s used of 60 s**,
so the daemon's block list was empty (`v2-4-0-0-false-0`, `"blocked": []`) and the extension
correctly let Netflix load.

## What was measured

| Check | Result |
|---|---|
| Daemon `/api/policy` at 10:32 | `blocked: []`, version `v2-4-0-0-false-0` |
| Rule counter (`rules.usage-state.json`, rule-009) | 31 s, 5 sessions, period `2026-12-16` |
| Site log (`usage-days/2026-12-16.json`, netflix.com) | 60 s, 7 opens |
| Extension's saved policy history | `… v2-4-1-0` (1 site blocked, last night) then `v2-4-0-0` (midnight reset) |
| Enforcer loop speed | one tick about every 1.2 s |
| Fixed extension in a fresh Vivaldi 8.2 test profile, daemon saying "netflix blocked" | rule installed, `netflix.com/browse` sent to `ui/blocked.html`, handoff posted |

So the extension code from `4e5bb24` blocks when the daemon says to. The daemon just was not
saying to.

## Second problem: the two Netflix counters disagree

The block list reads the **rule counter** (31 s). The **site log** says 60 s. Both come from the
same enforcer loop (`cli/src/services/usage_clock/tick_recorder.rs`), but they count differently:

- The rule counter (`core/src/services/usage_state.rs`, `advance_rule_usage`) gives **no time** to
  the first tick of each visit and to the tick when you come back within 5 s.
- The site log credits every tick on the site, including the gap just before you arrived.

With many short visits (open, check, reload, toggle the extension), each visit loses about one
tick (~1.2 s) on one side and gains about one on the other. Seven short visits explain part of
the 29 s gap. **Guess, not measured tick by tick:** the rest comes from the same edge effects on
the 5 s "away" handling.

Result: short visits let you watch more than the 1 minute before the block starts.

## Third problem: the in-page check never blocks rule sites

`content.js` asks the daemon `/api/evaluate` on every page. That route does not read the v2 block
list, so it answers `ALLOW` for Netflix even when Netflix is over its limit. Only the network rule
(DNR) and the "move open tabs" step block it.

## How Cold Turkey's extension blocks

**Where the evidence came from.** The Chrome build of the extension is not on this Mac. The two
extension IDs in `~/Library/Application Support/Google/Chrome/NativeMessagingHosts/com.coldturkey.coldturkey.json`
(`pganeibhckoanndahmnfggfoeofncnii` and `efnolkfmdbinpkbnfigocgfglnhahldj`) are not installed in
any browser. The decompiled C# on Google Drive (`CTBL-Decompiled/src/CTMsgHostChrome`) could not
be read: every read timed out. So the main evidence is the **Safari** build's in-tab script,
`ct.js` (556 lines), unpacked from `~/Downloads/Cold_Turkey/Cold_Turkey_Mac_Installer.pkg`.
**Guess:** the Chrome build works the same way, since it uses the same message format.

What `ct.js` does. You were right that it puts a script inside every tab:

- **It keeps no block list.** On page load it sends `url@<isTopFrame>@<tabActive>@<url>` to
  Cold Turkey's Mac app, and the app decides.
- **It checks again every 4 s**, and also when the tab gets focus back. It re-checks 100 ms after
  Back/Forward (`popstate`) and when a page comes back from the back/forward cache (`pageshow`).
  On YouTube it also re-checks after each video change (`yt-navigate-finish`).
- **How it blocks:** the reply must name the page's current URL, so an old reply can't block the
  wrong page. Then the script calls `window.stop()` and sends the tab to the extension's own
  `ctFrame.html?reason=<base64>` page.
- **On the block page:** if Back or the back/forward cache brings you to the block page, it
  reloads. A reload opens the original site again, and that gets blocked again.
- **Its weak spot:** it does not watch `history.pushState`. So in-page moves on apps like Netflix
  are only caught by the 4 s check.
- **Checking the extension from outside the browser:** the Mac app reads each browser's
  `Secure Preferences` file. It flags the extension when it is turned off (`disable_reasons`,
  `state`), when it is not allowed in private windows, or when it can't run on all sites. This is
  `BrowserExtensionProbe.swift` in your Swift rebuild under `~/Documents/Codex/2026-11-03/…`.

## Leko compared with Cold Turkey

| | Cold Turkey | Leko today |
|---|---|---|
| Who decides | The Mac app, on every check | The daemon makes the list, and the extension caches it |
| In-tab check | On load, then every 4 s, on focus, on Back/Forward, on cache restore | On load and on `pushState`/`replaceState` only. It asks `/api/evaluate`, which ignores the rule block list |
| Network-level block | None in the Safari build | DNR redirect rule (fixed in `4e5bb24`) |
| Tabs already open when a limit runs out | Caught within 4 s by the in-tab check | Moved when the worker hears a new policy, either from the live stream or the 30 s alarm |
| Extension turned off | The Mac app reads `Secure Preferences` | The enforcer's browser guard closes Vivaldi after 30 s |

## Recommended fixes (not started)

1. **Count every second of a visit.** In `advance_rule_usage`, credit the first tick of a visit
   and the tick when you come back, so the rule counter matches the site log.
2. **Make the in-tab check use the rule block list.** Make `/api/evaluate` return BLOCK for any
   domain on the v2 block list.
3. **Copy Cold Turkey's in-tab checks.** Add a 4 s re-check in `content.js` while the tab is
   visible, plus checks on focus and `pageshow`. A limit that runs out mid-show then blocks within
   about 4 s, even if the worker is asleep.
