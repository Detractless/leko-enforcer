# Contract: reply-thumbs

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Each finished AI reply on the card gets a thumbs up and a thumbs down. Every click is saved on this Mac with the reply, the question it answered and the earlier messages on the card, so rated replies can be found and reviewed later.

## Domains
Domains: ui, data

## Acceptance criteria
- AC-001: Each finished reply on the card shows a thumbs up and a thumbs down under its text; a reply still being written out shows none.
  - evidence: ui/src/native/thread/reply_thumbs/thumb_row.rs "only finished replies show thumbs"
  - breaker: thumbs appear under a reply that is still streaming, or a finished reply has none.
- AC-002: Clicking a thumb fills it; clicking the same thumb again clears it; clicking the other thumb switches to it, so at most one is filled.
  - evidence: ui/src/native/thread/reply_thumbs/reply_ratings.rs "a second click clears and the other thumb switches"
  - breaker: a second click leaves the thumb set, or both thumbs end up filled.
- AC-003: A click on a thumb rates the reply it sits under at any scroll position of the card, and the pointer shows a hand over each thumb.
  - evidence: ui/src/native/thread/reply_thumbs/thumb_row.rs "a thumb click finds its reply at any scroll position"
  - breaker: after scrolling, a click rates the wrong reply or misses the thumb.
- AC-004: Each click appends one line to `~/Library/Application Support/Leko/reply_ratings.jsonl` holding `v`, `rated_at_ms`, `rating` (`up`, `down` or `cleared`), `reply_id`, the full `query` and `reply`, and `earlier` (the card's earlier questions and replies, oldest first).
  - evidence: ui/src/native/thread/reply_thumbs/reply_ratings.rs "each click appends one full line with the earlier turns in order"
  - breaker: a line misses the question or earlier turns, the order is reversed, text is cut short, or a click rewrites the file.
- AC-005: A failed save (folder missing, file not writable, disk full) logs one line and the thumb still shows; the pill never reads, rewrites or truncates the file, so earlier lines stay readable.
  - evidence: ui/src/native/thread/reply_thumbs/reply_ratings.rs "a failed save logs one line and leaves the file alone"
  - breaker: a write error panics or freezes the card, or the file is truncated or rewritten.
- AC-006: A reply keeps one id from the moment it lands on the card, so every line for that reply shares it and its newest line is its current rating; two replies never share an id.
  - evidence: ui/src/native/thread/reply_thumbs/reply_ratings.rs "the same reply keeps its id across clicks"
  - breaker: the id changes on each click, or two replies in the same millisecond get the same id.
- AC-007: Each finished reply grows by exactly one thumb row, and no reply text is moved under the row or cut off. When the reply has a "Show more" tab, the row sits below that tab with no overlap between the tab's and the thumbs' click areas, both collapsed and expanded; the saved line still holds the full reply.
  - evidence: ui/src/native/thread/reply_thumbs/thumb_row.rs "a finished reply grows by one thumb row"
  - breaker: the row overlaps the next question, the reply text or the "Show more" tab, a click on the tab rates the reply, or a streaming reply already holds the extra space.
- AC-008: The layout rules hold: no touched code file over 350 lines, `ui/src/native/thread/` and `ui/src/native/thread/reply_thumbs/` at most 8 code files each, no new crate in `Cargo.lock`, and no change to leko-voice or the daemon.
  - evidence: ui/src/native/thread/reply_thumbs/thumb_row.rs "the thumbs work keeps the layout rules"
  - breaker: `bubble_layers.rs`, `card_layers.rs` or `app.rs` grows past 350 lines, or a ninth code file lands in either folder.

## Checklist coverage
- UI-1 -> criterion:AC-005
- UI-2 -> out-of-scope: the card's other buttons (close, menu, Show more) are mouse targets with no keyboard focus either; keyboard rating would need card-wide focus handling, a separate feature.
- UI-3 -> criterion:AC-007
- DATA-1 -> criterion:AC-005
- DATA-2 -> criterion:AC-005
- DATA-3 -> out-of-scope: this is the first version of the file; each line carries `"v":1` so a later shape can be told apart.

## Edge cases
- The same thumb clicked twice quickly -> AC-002
- A thumb clicked while the next reply is still streaming in -> AC-001
- The card scrolled to the middle of a long thread before the click -> AC-003
- A reply several thousand characters long -> AC-004
- A long reply with a "Show more" tab, collapsed and then expanded -> AC-007
- The Leko folder is missing, read-only, or the disk is full -> AC-005
- Two replies land in the same millisecond -> AC-006
- The 12-turn cap drops an old turn that was rated -> AC-006
- The card is closed and reopened -> out-of-scope: a new card starts fresh, so its `earlier` list starts empty; older cards are not linked.

## Out of scope
- A screen for browsing ratings; review is done by asking Claude to read the file.
- Sending ratings to leko-voice or using them to change future answers.
- Rating the user's own messages; only AI replies get thumbs.
- Uploading or syncing the file anywhere.
- A note or reason box with a rating.

## Decisions
- D1 storage: the pill appends to `~/Library/Application Support/Leko/reply_ratings.jsonl`, next to `decision_log.jsonl` | the card already holds every full question and reply; leko-voice keeps only 160 characters for 50 s and its `main.rs` is at 349 lines | REVERSIBLE
- D2 line shape: one JSON object per click, `{v, rated_at_ms, rating, reply_id, query, reply, earlier: [{query, reply}]}`; the newest line per `reply_id` is the current rating | append-only is crash-safe and each line reads on its own | REVERSIBLE
- D3 reply id: the millisecond time the reply landed on the card, with `-2`, `-3` added if that time repeats | no voice or message change needed | REVERSIBLE
- D4 look: two outline thumbs at the left under the reply text, in the card's ink color, faint until hovered, filled when chosen, drawn as vector paths like the mic icon | matches the card's existing icons | REVERSIBLE
- D5 files: a new subfolder `ui/src/native/thread/reply_thumbs/` holding `mod.rs`, `thumb_row.rs` (icons, layers, layout and hit math) and `reply_ratings.rs` (toggle rule, id, line building and append); `thread/` keeps 6 code files plus one folder | the folder name matches the contract for the plan gate and leaves `thread/` room to grow | REVERSIBLE
- D6 earlier messages: every question and reply on the card since it opened, up to the existing 12-turn cap | that is what was on screen when the rating was given | REVERSIBLE
- D7 tests: headless unit tests only; file writes go to a temp folder, never the real Leko folder; no on-screen `.mjs` suites; the look is checked by eye in the live app | standing rules | REVERSIBLE
- D8 branch and release: `feat/reply-thumbs` from `main`; the live app is rebuilt and restarted only after the tests pass and it merges | same flow as the earlier card rounds | REVERSIBLE
