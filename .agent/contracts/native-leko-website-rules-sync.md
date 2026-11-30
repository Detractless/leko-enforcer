# Contract: native-leko-website-rules-sync

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every placeholder is replaced with real text. `/contract open native-leko-website-rules-sync` refuses a contract that is not complete.

## Goal

The browser blocks v2 website rules the moment a navigation starts, using the same schedules, time limits, session limits, and passes that `leko enforce` already applies. Maeve speaks the exact v2 status instead of a classifier label, and granting a Pass unblocks the site without restarting Chrome.

## Domains

Domains: ui, web, cli, data

## Acceptance criteria

- AC-001: A local policy endpoint returns the current v2 website block set, rule names, deadlines, remaining time, and active passes from `rules.json`, `rules.usage-state.json`, and `rules.pass-state.json`, with no 8 second per-navigation dependency.
  - evidence: `tests/wae-daemon/test_website_policy_endpoint.py "v2 policy endpoint returns blocked domains rules and passes"`
  - breaker: The extension still waits for a classifier round trip, or the endpoint omits a schedule, limit, or pass.
- AC-002: The extension caches the active policy locally and refreshes it on startup, navigation, tab activation, window focus, and an SSE policy event stream from the daemon, with a 30 second alarm only as fallback, so a blocked domain is known before the page body is evaluated.
  - evidence: `tests/js/website-rules-sync.test.mjs "policy sync caches active domains and refreshes on change"`
  - breaker: Every navigation re-fetches full policy, the cache stays stale after a rule change, or a Pass takes longer than 2 seconds to unblock.
- AC-003: Blocked domains are stopped at request time with `declarativeNetRequest` dynamic rules and land on `ui/blocked.html`, without waiting for `document_idle` evaluation; because that redirect bypasses `/api/evaluate`, the extension background worker detects the instant block from a webNavigation event and sends a lightweight local handoff request with a cooldown to the daemon so Maeve still speaks the exact v2 status and shows the pill reply card, while `blocked.html` stays 100 percent offline and makes no handoff request.
  - evidence: `tests/js/website-rules-sync.test.mjs "dynamic rules block domains before page evaluation"`
  - evidence: `tests/js/website-rules-sync.test.mjs "background worker sends handoff on instant dnr block"`
  - breaker: A blocked page loads its body first, the local scene never appears, or no handoff reaches Maeve because the offline page was expected to call the daemon.
- AC-004: Specific Websites, Allow Only Websites, active schedules, exhausted Time Limits, and exhausted Session Limits are all reflected in the extension block set, with Allow Only implemented as a priority 1 catch-all block or redirect rule that excludes localhost and extension URLs plus priority 2 allow rules for allowed domains and domains covered by active Passes.
  - evidence: `tests/wae-daemon/test_website_policy_endpoint.py "website rules schedules and limits drive blocked state"`
  - evidence: `tests/js/website-rules-sync.test.mjs "allow only rules use priority one catch all and priority two allows"`
  - breaker: A scheduled rule, allow-only rule, or exhausted limit is ignored, or the catch-all blocks localhost or the extension itself.
- AC-005: Granting a Pass changes the daemon policy version immediately, and the extension picks it up through SSE or a version check on the next navigation, tab activation, or window focus, removes the matching DNR rule, clears the extension cache, and lifts any active curtain within 1 to 2 seconds without a Chrome restart; the 30 second alarm is only a fallback.
  - evidence: `tests/js/website-rules-sync.test.mjs "pass grant unblocks without chrome restart"`
  - breaker: A pass stays blocked until restart, or only the 30 to 60 second alarm path can remove it.
- AC-006: The block handoff is sent by the extension background worker and carries rule name, state, deadline, remaining time, and pass status, with the exact speech string built by the daemon from v2 data, and Maeve speaks one deterministic sentence such as "youtube.com is paused for Work Focus until 5:00 PM" instead of a classifier label.
  - evidence: `tests/python/cli/test_blocked_page.py "v2 status reaches the spoken handoff"`
  - evidence: `tests/ui/pill-block-handoff.test.mjs "v2 status produces one spoken reply card"`
  - breaker: The pill says a generic reason, speaks stale time, or emits more than one card.
- AC-007: `ui/blocked.html` keeps both Climber and Gardener scenes, automatic theme, hidden-tab pause, reduced motion, and zero buttons, branding, domain text, or duplicate pill, and the manifest documents why `declarativeNetRequest` and `alarms` are needed.
  - evidence: `tests/js/blocked-page-scenes.test.mjs "one scene per block with no buttons branding or duplicate pill"`
  - evidence: `tests/js/blocked-page-manifest.test.mjs "manifest documents instant block permissions"`
  - breaker: The instant-block path replaces the calm page with a browser error, duplicates the pill, or leaves new permissions unexplained for store review.
- AC-008: Protected hashes change only for `src/blocker-extension/` and `src/daemon/`; `src/page-regions/regions.mjs`, `enforcers/`, `voice/audio_io/`, and `voice/normalization/` stay byte identical.
  - evidence: `tests/python/cli/test_blocked_page.py "only blocker extension and approved daemon hook hashes changed"`
  - breaker: An unrelated protected path is modified or the digest test still pins the old bytes.
- AC-009: Every touched file is strictly under 350 lines, every touched directory has at most 8 immediate entries, no touched file contains an em dash, and new extension code files go inside existing subfolders so `src/blocker-extension/` stays at 8 immediate entries.
  - evidence: `tools/contract-runtime/check_structure.py:11`
  - breaker: A new sync module exceeds the cap, the extension directory gains a ninth entry, or an em dash enters guarded code.
- AC-010: All automated verification is deterministic and headless, with no live LaunchAgent changes and no writes to the working `/Users/calibro/Projects/leko-enforcer` checkout during tests.
  - evidence: `tests/wae-daemon/test_website_policy_endpoint.py "v2 policy endpoint test is headless and non mutating"`
  - breaker: A test depends on the GUI daemon, a live agent, or mutates the working project tree.
- AC-011: Missing, empty, corrupt, or older-version rules files are reported plainly, leave the last good policy in place, and never overwrite user data.
  - evidence: `tests/wae-daemon/test_website_policy_endpoint.py "bad rule files keep last good policy"`
  - breaker: A corrupt file wipes the block set or destroys the rule store.

## Checklist coverage

- UI-1: The blocked page is a static full-screen scene with no form states -> out-of-scope: empty, loading, and error states belong to the pill card
- UI-2: Pass actions remain available through the existing keyboard accessible pill -> criterion:AC-005
- UI-3: Captions and scenes stay readable at the smallest and largest supported window sizes -> criterion:AC-007
- WEB-1: Policy refresh has a timeout and the extension keeps the last good cached policy on failure -> criterion:AC-001
- WEB-2: Rule names, domains, and status strings are checked before display or speech -> criterion:AC-006
- WEB-3: Repeating a sync, a reload, or a pass grant does not duplicate rules or cards -> criterion:AC-005
- CLI-1: No new command arguments are introduced, and existing pass commands keep their usage output -> out-of-scope: this feature changes policy delivery only
- CLI-2: Endpoint errors are reported in stderr and the policy endpoint returns a non success status on bad input -> criterion:AC-011
- CLI-3: Repeated enforcement ticks and repeated policy reads are safe and report the same state -> criterion:AC-004
- DATA-1: Policy snapshot writes use temp file plus rename so a crash leaves the old snapshot readable -> criterion:AC-001
- DATA-2: Missing or corrupt rule files are reported and leave the last good policy in place -> criterion:AC-011
- DATA-3: Version 1 rule files still load or the user is told how to convert them -> criterion:AC-011

## Edge cases

- An empty `rules` array still yields an empty block set and no handoff -> criterion:AC-001
- A rule has a malformed site list or an unparsable deadline and is skipped without breaking the rest of the policy -> criterion:AC-011
- A Pass is granted while a block page is open and the curtain must lift without a browser restart -> criterion:AC-005
- The daemon is unavailable during a policy refresh and the extension keeps the last good cached block set -> criterion:AC-001
- Two rules match the same domain with different deadlines and the earlier or more specific deadline wins -> criterion:AC-004
- A hostile rule name contains control characters and reaches the pill only as sanitized text -> criterion:AC-006

## Out of scope

- No new browser extension, no second blocked page, and no duplicate floating pill.
- No changes to `src/page-regions/`, `enforcers/`, `voice/audio_io/`, or `voice/normalization/`.
- No LaunchAgent changes, no live daemon deployment during tests, and no Chrome Web Store or AMO submission.
- No new speech model or new recognition engine; Maeve uses the existing speaker.
- No rewriting of the Climber or Gardener scenes beyond keeping them reachable.
- No new CLI commands; Pass granting stays in the existing CLI and pill paths.

## Decisions

- Use declarativeNetRequest dynamic rules for instant request-time blocking | It blocks before page evaluation instead of waiting eight seconds | REVERSIBLE
- Serve policy from a lightweight local HTTP endpoint plus SSE and cache it in chrome.storage.local | MV3 service workers sleep, so a stored snapshot with push events is safer than a persistent socket | REVERSIBLE
- Refresh policy on startup, navigation, tab activation, window focus, and SSE, with a 30 second alarm only as fallback | A Pass unblocks within 1 to 2 seconds instead of waiting for the alarm | REVERSIBLE
- Build the exact speech string in the daemon handoff requested by the background worker | The daemon already evaluates deadlines and pass state, and blocked.html stays offline | REVERSIBLE
- Use a priority 1 catch-all DNR rule that excludes localhost and extension URLs plus priority 2 allow rules | Allow Only Websites and active Passes unblock cleanly without a Chrome restart | REVERSIBLE
- Keep new extension files inside existing subfolders | src/blocker-extension stays at eight immediate entries | REVERSIBLE
- Authorize protected hash changes only for the extension and daemon | Every other protected path stays byte identical | REVERSIBLE
- Add two new test files and extend existing tests | Keeps all touched directories at or below eight entries | REVERSIBLE
- Keep the calm page and spoken handoff exactly as they are | Instant blocking must not regress the approved visual design | REVERSIBLE
