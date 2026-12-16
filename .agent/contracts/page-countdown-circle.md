# Contract: page-countdown-circle

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
On a website with a daily time limit (like Netflix under No_TV), a small circle in the corner of the page shows the time left, as `m:ss` with a ring that empties. When it reaches zero the tab moves to the Leko block page.

## Domains
Domains: ui, web

## Acceptance criteria
- AC-001: The daemon answers `GET /api/time-left?domain=netflix.com` with the seconds left today for a site under a time-limit rule, using the Mac's time zone and the rule's usage counter.
  - evidence: daemon/tests/time_left.rs "time left counts down from the daily limit for a limited site"
  - breaker: the answer ignores usage already spent today, or uses the UTC day instead of the local day.
- AC-002: For a site with no time-limit rule, or a rule that is off, the daemon says there is no limit, and the page shows no circle.
  - evidence: daemon/tests/time_left.rs "a site without a time limit has no time left answer"
  - breaker: a circle appears on every website, or on a site whose rule is turned off.
- AC-003: The circle shows minutes and seconds (`0:42`, `12:05`) and its ring is full at the limit and empty at zero.
  - evidence: tests/js/countdown-circle.test.mjs "the circle shows minutes and seconds and empties as time runs out"
  - breaker: seconds show without a leading zero (`0:5`), or the ring fills instead of emptying.
- AC-004: The circle counts down once per second while the tab is visible, stops while the tab is hidden, and takes the daemon's number again every 10 s.
  - evidence: tests/js/countdown-circle.test.mjs "the circle counts only while the tab is visible and re-syncs with the daemon"
  - breaker: time keeps falling in a background tab, or the circle drifts away from the daemon for good.
- AC-005: When the circle reaches zero, the tab asks the extension for the block page instead of waiting for the next policy update.
  - evidence: tests/js/countdown-circle.test.mjs "at zero the tab asks for the block page"
  - breaker: the circle sits at `0:00` while the video keeps playing.
- AC-006: When the daemon cannot be reached or answers with bad data, the circle stays hidden, and blocking still works through the existing block rules.
  - evidence: tests/js/countdown-circle.test.mjs "no answer or a bad answer hides the circle"
  - breaker: a broken daemon shows `NaN:NaN`, or a stuck circle that never moves.
- AC-007: Reloading the page, or moving within the site (Netflix in-page navigation), keeps exactly one circle.
  - evidence: tests/js/countdown-circle.test.mjs "a reload or in-page move keeps one circle"
  - breaker: each in-page move adds another circle on top of the last.

## Checklist coverage
- UI-1 -> criterion:AC-006
- UI-2 -> out-of-scope: the circle only shows information and has nothing to click or type
- UI-3 -> criterion:AC-003
- WEB-1 -> criterion:AC-006
- WEB-2 -> criterion:AC-001
- WEB-3 -> criterion:AC-007

## Derived checklist
Not used: Domains is ui, web.

## Edge cases
- Usage already over the limit when the page opens (time left 0) -> AC-005
- Daemon down, slow (over a 2 s timeout), or returns a negative or text number -> AC-006
- Netflix moves between pages without a full load -> AC-007
- The tab sits in the background for an hour -> AC-004
- Local midnight passes while the circle is showing -> AC-001
- A site matched by a subdomain (`www.netflix.com` under `netflix.com`) -> AC-001
- Two time-limit rules cover the same site -> out-of-scope: show the smaller time left; matching how the enforcer picks the lowest is kept as is, no new merging rules

## Out of scope
- Session-count limits and schedule-only blocks: only time-limit rules get a circle.
- Apps outside the browser: the pill already shows their timer.
- Moving, hiding or restyling the circle from settings.
- The three fixes in docs/netflix-block-investigation.md (counter accuracy, in-tab block check, 4 s re-check).

## Decisions
- New daemon route `/api/time-left` in daemon/src/site_routes/usage_site/time_left.rs, reading rules plus the usage file the same way `build_v2_policy` does | one source of truth with the block list; daemon/src already holds 8 code files | REVERSIBLE
- New content script src/blocker-extension/countdown-circle.js, asking the background worker for the time left by message | content scripts on https pages cannot reliably reach 127.0.0.1; background.js is at 350 lines, so it only gains a short handler after compacting | REVERSIBLE
- The circle counts down on its own each second and re-syncs every 10 s | the usage file is written only every 30 s, so a pure daemon number would jump in steps | REVERSIBLE
- Bottom-right corner, 56 px circle, highest z-index, inside a shadow root | out of the way of video controls on the left; a shadow root keeps site CSS from breaking it | REVERSIBLE
- The ring turns red when under 1:00 is left | a clear warning before the page is taken away | REVERSIBLE
- The circle ignores clicks (pointer-events: none) | it must never block the page's own buttons | REVERSIBLE
