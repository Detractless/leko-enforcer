# Decision page: native-leko-blocked-page

These are the choices only you can make. Each has one recommendation so you can approve the page as-is or tell me which line to change. Nothing here starts code.

## Live wiring audit answers

a) The extension uses HTTP `fetch` to `http://127.0.0.1:8765/api/evaluate`, not a WebSocket and not polling at a fixed interval. It runs on navigation and DOM-stability events, with an 8 second abort timeout and PENDING retries every 1500 ms up to five times. There is no alarm, keepalive port, or MV3 sleep mitigation, and its cache is in-memory with a 60 second TTL.

b) It does not block locally in about 0 ms. There is no `declarativeNetRequest` and no cached v2 rule evaluation. Each uncached navigation waits on the localhost round trip behind the verification curtain; a timeout fails closed to a block.

c) Nothing opens `ui/blocked.html` today. It is declared in `web_accessible_resources` but never referenced by extension code. The contract now has AC-010: a BLOCK verdict opens `chrome.runtime.getURL("ui/blocked.html")` in that tab once, with a cooldown; ALLOW and PENDING never open it, and a timeout opens the local page with a generic reason.

d) The existing path is not enough. `leko enforce` writes `pill-events.json` with `event:blocked`, kind, target, and time, but the target is a browser bundle id, there is no domain or reason, the Rust poller turns it into a 2.2 second "Blocked" state, and voice never reads that file. The extension verdict writes no pill event. A minimal `src/daemon/` hook is required to emit a rich block event with domain, reason, and cooldown, plus a small consumer in the voice pill path that calls the existing `emit_reply_card` and `emit_speaking`. This is item 2 below and needs your approval before `/contract open`.

e) V2 website rules and `rules.pass-state.json` do not reach the extension today. Both files are empty in this installation. The extension reads only `/api/evaluate` and its own `chrome.storage.local` adapters. Pass-state sync is out of scope for this milestone; the pill and CLI keep Pass behavior.

1. Scene selection: should blocks alternate between Climber and Gardener, or pick randomly each time? Recommended: alternate with a random starting scene, so two blocks in a row do not repeat but the first scene is not predictable.

2. Pill handoff and daemon hook: the existing `pill-events.json` event has no domain or reason and cannot produce speech. Recommended: approve one minimal `src/daemon/` hook that emits a rich local block event with domain, reason, and cooldown, and let the existing voice pill path turn it into the spoken reply card. This is the only change outside `src/blocker-extension/` in this milestone.

3. Pass unlocking: should the blocked page offer a Pass control? Recommended: no. Keep Pass in the CLI and pill so the page has zero buttons and stays speech-first.

4. Font asset: should the Patrick Hand woff2 and its SIL OFL license be added to the extension bundle? Recommended: yes, bundle both locally with attribution in NOTICE, so captions keep their handwritten style with no CDN request.

5. Store readiness: should this milestone add icons, a Firefox gecko id, and written permission notes, or only change the page? Recommended: add the manifest and packaging notes now, but do not submit to Chrome Web Store or Firefox AMO yet.

6. Host permissions: should the broad all-urls host permission be kept or replaced with optional host permissions? Recommended: keep it and document why content scripts must inject on arbitrary sites, since the current block verdict comes from page evaluation.

7. Protected hashes: should the five digest tests be updated for the extension only? Recommended: yes, change only `src/blocker-extension/` entries plus the approved daemon hook entry, and leave every other protected path byte identical. The Python handoff and protected-path tests are combined into one new file so `tests/python/cli/` stays at 8 entries.

8. Live smoke test: where should the `example.com` check run? Recommended: as a recorded manual plan using the real daemon on localhost, without touching live LaunchAgents or the `/Users/calibro/Projects/leko-enforcer` working tree during automated tests.

9. Local page redirect: should a BLOCK verdict open `blocked.html` in the same tab, with a cooldown? Recommended: yes, and leave ALLOW and PENDING untouched. AC-010 now covers this because the page is currently never opened.

10. Finalized mockup: should the scenes be ported one to one from `leko_blocked_page_mockup.html`? Recommended: yes, keep its SVG names, motion, and captions rather than redrawing. AC-011 now covers this once you provide the file.

## Directory cap check

`src/blocker-extension/` has 8 immediate entries and stays at 8 because the font and license go inside `ui/`, which goes from 2 to 4. `tests/js/` does not exist yet and will have 3. `tests/ui/` has 7 and goes to 8 with one new test. `tests/python/cli/` has 7 and goes to 8 with one combined test file. All four directories are at or below 8 after the planned additions.
