# Decision page: native-leko-website-rules-sync

These are the choices only you can make. Each has one recommendation so you can approve the page as-is or tell me which line to change. This is still Phase 1, so no code has been written.

1. Instant block mechanism: declarativeNetRequest dynamic rules or a cached local verdict in the content script? Recommended: declarativeNetRequest dynamic rules, with a priority 1 catch-all that excludes localhost and extension URLs and priority 2 allow rules for allowed domains and active Passes, because they stop the request before page evaluation and remove the 8 second classifier wait.

2. Policy transport: a lightweight local HTTP endpoint cached in chrome.storage.local, a persistent WebSocket, or native messaging? Recommended: local HTTP plus an SSE event stream and chrome.storage.local, because MV3 service workers sleep and a stored snapshot with push events survives that.

3. Refresh timing: on extension startup only, a short alarm, or fast events from the daemon? Recommended: startup, navigation, tab activation, window focus, and an SSE change signal, with the 30 second alarm only as fallback, so a Pass unblocks within 1 to 2 seconds without a Chrome restart.

4. Pass unblocking: should the daemon push an updated policy, or should the extension poll rule files itself? Recommended: daemon-driven policy refresh through SSE or a fast policy-version check on the next tab or navigation event, because the CLI and core already own Pass evaluation and plain HTTP cannot push.

5. Spoken status: should the daemon build the exact speech string, or should the pill format fields from the handoff? Recommended: daemon-built speech string, because the daemon already has rule name, deadline, remaining time, and Pass state.

6. Local page on an instant block: should declarativeNetRequest redirect straight to `ui/blocked.html`, or block the request and let the extension open the page? Recommended: direct redirect to the local page, with the existing curtain as fallback if the browser rejects that redirect. The background worker, not the offline page, detects the block from a webNavigation event and fires a cooldown-limited handoff request to the daemon so Maeve still speaks the exact v2 status.

7. Protected path authorization: should the digest tests be updated for `src/blocker-extension/` and `src/daemon/` only? Recommended: yes, and leave `src/page-regions/regions.mjs`, `enforcers/`, `voice/audio_io/`, and `voice/normalization/` byte identical.

8. Test layout: should we add two new deterministic test files and extend existing ones? Recommended: yes, add `tests/js/website-rules-sync.test.mjs` and `tests/wae-daemon/test_website_policy_endpoint.py`, extend the existing CLI, UI, and blocked-page tests, and place new extension code only inside existing subfolders so every touched directory stays at or below 8 entries.

9. Last good policy: when a rules file is corrupt or missing, should the extension keep blocking from the last good snapshot or unblock everything? Recommended: keep the last good snapshot and report the problem plainly, so a bad file cannot silently open a blocked site.
