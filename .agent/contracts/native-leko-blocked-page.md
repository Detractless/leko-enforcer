# Contract: native-leko-blocked-page

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every placeholder is replaced with real text. `/contract open native-leko-blocked-page` refuses a contract that is not complete.

## Goal

When a website is blocked, the user sees one calm speech-first page with either a Climber or Gardener scene, while the existing floating leko-pill gives the spoken explanation and reply card. The page works offline, stays store-safe, and adds no second UI or controls.

## Domains

Domains: ui, web

## Acceptance criteria

- AC-001: `src/blocker-extension/ui/blocked.html` loads with no network request, uses no `innerHTML`, ships `PatrickHand-Regular.woff2` and its SIL OFL license locally, follows `prefers-color-scheme`, pauses animation when `document.hidden` is true, and reduces motion under `prefers-reduced-motion`.
  - evidence: `tests/js/blocked-page-store-safety.test.mjs "blocked page is offline store-safe"`
  - breaker: A CDN link, remote font, `innerHTML` write, missing license, hard-coded dark theme, or animation continuing in a hidden tab ships to the store.
- AC-002: The Climber scene shows a fading uneven cliff below an open gap and a summit ledge with a tree and flower, continuously animates a calm endless climbing loop on the lower cliff without crossing the gap, and displays exactly "You can't see the whole climb. However, you can choose your next step."
  - evidence: `tests/js/blocked-page-scenes.test.mjs "climber loops below the gap and keeps exact caption"`
  - breaker: The climber crosses the gap to the ledge, the loop stops, the lower cliff does not fade, or the caption is reworded.
- AC-003: The Gardener scene shows a still sun, a whisper-soft spotlight, a stationary gardener watering one living plant, untouched monochrome creeping vines and wild weeds on the right, and displays exactly "Attention is water. Give it to what you want to grow."
  - evidence: `tests/js/blocked-page-scenes.test.mjs "gardener scene keeps weeds untouched and exact caption"`
  - breaker: The gardener walks, the watering target is unclear, the spotlight is harsh, or the caption is reworded.
- AC-004: Each block shows exactly one of the two scenes, alternates or randomly selects between them, and the page contains zero buttons, zero blocker branding, and zero copy of the floating pill or reply card.
  - evidence: `tests/js/blocked-page-scenes.test.mjs "one scene per block with no buttons branding or duplicate pill"`
  - breaker: Both scenes appear at once, the same scene always appears, or a second pill or control is rendered inside the webpage.
- AC-005: A block emits one lightweight local event carrying the domain and the active rule or reason, a short cooldown suppresses repeat events, and the existing floating pill turns that event into one deterministic spoken explanation plus one reply card above the pill.
  - evidence: `tests/python/cli/test_blocked_page.py "block event carries domain reason and cooldown"`
  - evidence: `tests/ui/pill-block-handoff.test.mjs "one block event produces one spoken reply card"`
  - breaker: The page speaks by itself, the pill shows no explanation, the domain or reason is missing, or one hold produces several cards.
- AC-006: A website domain rule from `rules.json` reaches the block event as its reason when one matches, `blocked.html` renders only the chosen scene and its two-line caption and never a domain, rule name, or reason, sanitized domain and reason text appear only in the floating pill reply card and spoken explanation, and Pass unlocking stays in the CLI and pill.
  - evidence: `tests/python/cli/test_blocked_page.py "domain rule reason reaches pill card but never the page"`
  - breaker: A domain or reason leaks into `blocked.html`, a rule reason is dropped, a hostile value becomes markup, or a Pass control appears on the page.
- AC-007: `src/blocker-extension/manifest.json` is MV3 ready for Unlisted Chrome Web Store and Firefox AMO with icons, a Firefox gecko id, documented host permissions, and a reproducible package that keeps LICENSE and NOTICE with it.
  - evidence: `tests/js/blocked-page-manifest.test.mjs "manifest has icons gecko id and permission notes"`
  - breaker: The package has no icons, Firefox refuses it for a missing id, or a reviewer cannot explain why the host permissions exist.
- AC-008: The protected-path digest changes only for `src/blocker-extension/` and, if the decision page approves it, one minimal `src/daemon/` hook file, while `src/page-regions/regions.mjs`, `enforcers/`, `voice/audio_io/`, and `voice/normalization/` stay byte identical, and a deterministic plus live `example.com` smoke plan is recorded without touching live LaunchAgents or `/Users/calibro/Projects/leko-enforcer` during tests.
  - evidence: `tests/python/cli/test_blocked_page.py "only blocker extension and approved daemon hook hashes changed"`
  - breaker: A protected path outside those two scopes is modified, the digest test still pins the old extension bytes, or a test depends on a live agent or the working project checkout.
- AC-009: Every touched file is at most 350 lines, every touched directory has at most 8 immediate entries, and no touched file contains an em dash.
  - evidence: `tools/contract-runtime/check_structure.py:11`
  - breaker: A new scene module exceeds the file cap, the extension directory gains a ninth entry, or an em dash enters guarded code.
- AC-010: On a BLOCK verdict the extension opens `ui/blocked.html` from `chrome.runtime.getURL` in the blocked tab with a short cooldown, ALLOW and PENDING verdicts do not open it, and a daemon timeout opens the same local page with a generic reason.
  - evidence: `tests/js/blocked-page-scenes.test.mjs "block verdict opens the local page once"`
  - breaker: The page is never opened, it opens on every retry or refresh, or a timeout leaves the user on a blank or remote error page.
- AC-011: Both scenes are a one-to-one offline port of the user supplied `leko_blocked_page_mockup.html`, including its SVG structure, the Climber cliff and endless loop, the Gardener still sun, soft spotlight, stationary watering, monochrome creeping vines and wild weeds, and both exact captions, with no Tailwind CDN or Google Fonts link.
  - evidence: `tests/js/blocked-page-scenes.test.mjs "scenes match the finalized mockup markup and motion"`
  - breaker: A scene is redrawn from scratch, a named SVG detail is missing, a caption changes, or a remote style or font is requested.
- AC-012: After the planned files are added, `src/blocker-extension/`, `tests/js/`, `tests/ui/`, and `tests/python/cli/` each have at most 8 immediate entries, with fonts and license inside `ui/` and the Python handoff and protected-path tests combined into one file in `tests/python/cli/`.
  - evidence: `tests/python/cli/test_blocked_page.py "planned test layout stays within directory caps"`
  - breaker: `tests/python/cli/` reaches nine entries, a font lands in the extension root, or a new top-level extension file pushes that directory past eight.

## Checklist coverage

- UI-1 -> out-of-scope: The blocked page is a static full-screen scene with no form, no empty state, no loading state, and no error state; the pill card owns those states.
- UI-2: Page actions are absent by design, and keyboard or touch users act through the existing accessible pill -> criterion:AC-005
- UI-3: Captions and scenes stay readable at the smallest and largest supported window sizes -> criterion:AC-003
- WEB-1: Offline operation means no request can time out, and the page always renders from local files -> criterion:AC-001
- WEB-2: Domain, rule and reason values are checked and inserted as text only in the pill card and spoken explanation, never on the page -> criterion:AC-006
- WEB-3: The cooldown and single-event emission make refresh, back, and repeat clicks idempotent -> criterion:AC-005

## Edge cases

- An empty `rules` array still blocks, so the event uses a generic reason and the scene renders -> criterion:AC-006
- A missing, duplicate, or hostile `domain` or `reason` query value leaves the page scene-only and gives the pill a safe generic reason as text -> criterion:AC-006
- A duplicate block event during the first explanation is dropped by the cooldown, so only one reply card appears -> criterion:AC-005
- A repeated BLOCK verdict while the local page is open does not open or reload it again -> criterion:AC-010
- A daemon timeout still opens the local page and the pill speaks a generic explanation instead of leaving a blank tab -> criterion:AC-010
- A hidden tab pauses the Climber or Gardener animation mid step and resumes without jumping -> criterion:AC-001
- A missing Patrick Hand file falls back to a local handwriting or sans font with no network request -> criterion:AC-001

## Out of scope

- No Pass button, unlock control, or rule editing in the blocked webpage.
- No changes to `src/daemon/`, `src/page-regions/regions.mjs`, `enforcers/`, `voice/audio_io/`, or `voice/normalization/` except the single minimal daemon hook explicitly approved on the decision page. Web speech and reply-card rendering stay in the existing voice pill path.
- No v2 `rules.json` or `rules.pass-state.json` sync into the extension in this milestone. The extension keeps using `/api/evaluate`, Pass behavior stays in CLI and pill, and the rich block event may read a matching website rule from `rules.json` for its reason.
- No native messaging host rewrite, LaunchAgent changes, or live daemon deployment during tests.
- No actual Chrome Web Store or Firefox AMO submission; this milestone only makes the bundle ready.
- No new speech model, no new recognition engine, and no change to the floating pill's visual design beyond receiving the block event.
- No Android or iOS blocked page.

## Decisions

- Alternate the two scenes with a random starting scene | Predictable variety without repeating the same block twice | REVERSIBLE
- Add one minimal daemon hook in `src/daemon/server.py` for a rich block event and keep speech with the pill | The existing file event has no domain or reason and the pill only shows a two-second state | REVERSIBLE
- Open the local page on BLOCK only, with a short cooldown | Retries and refreshes must not reopen or reload it | REVERSIBLE
- Render no domain, rule name, or reason on the page | The scene carries the calm and the pill owns the explanation | REVERSIBLE
- Port the finalized mockup one to one instead of redrawing | Preserves the SVG details and captions already approved | REVERSIBLE
- Keep Pass unlocking in CLI and pill | A speech-first page should have no controls | REVERSIBLE
- Bundle Patrick Hand woff2 with the SIL OFL license | Captions keep their handwritten tone without a CDN | REVERSIBLE
- Add icons, a Firefox gecko id, and permission notes before packaging | Unlisted CWS and AMO need these at review time | REVERSIBLE
- Keep all-urls host permission with a written justification | Content scripts must run on arbitrary blocked sites | REVERSIBLE
- Update protected hashes for the extension and the approved hook only | Keeps every other protected path byte identical | REVERSIBLE
