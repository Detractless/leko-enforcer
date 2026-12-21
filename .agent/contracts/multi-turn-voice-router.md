# Contract: multi-turn-voice-router

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Maeve understands follow-up turns inside the open pill thread: earlier turns of the thread reach the `voice_rs` router and slot filler, so "I want to block something", then "YouTube Shorts for two hours", then "Actually, make it three hours", then "Add Reddit too" build and edit one block. History is cleared on `thread_end`, `stop` and `ptt_cancel`, seals stay fail-closed through `core::allow_edit`, and the Facts Blob and `src/blocker-extension/` are not touched.

## Domains
Domains: none
Verify-Timeout: 1200

## Acceptance criteria
### Follow-up turns
- AC-001: After "I want to block something", the turn "YouTube Shorts for two hours" fills the pending block draft with the site YouTube Shorts and a length of 2 hours, and Maeve asks to confirm it.
  - evidence: voice_rs/tests/multi_turn/main.rs "a follow up fills the site and length of the pending block"
  - breaker: The second turn is routed on its own words only and is read as a question or a new unrelated request.
- AC-002: "Actually, make it three hours" changes the pending draft's length to 3 hours and keeps the site.
  - evidence: voice_rs/tests/multi_turn/main.rs "a correction changes the length and keeps the site"
  - breaker: The correction starts a new draft or adds 3 hours on top of 2.
- AC-003: "Add Reddit too" adds Reddit to the same draft, keeping YouTube Shorts and 3 hours.
  - evidence: voice_rs/tests/multi_turn/main.rs "add too puts a second site on the same draft"
  - breaker: Reddit replaces YouTube Shorts or creates a second block.
- AC-004: The length parser reads "two hours", "3 hours", "90 minutes", "an hour and a half" and "half an hour"; anything it cannot read makes Maeve ask again and never guesses a length.
  - evidence: voice_rs/tests/multi_turn/duration.rs "spoken lengths are read and unknown lengths are asked again"
  - breaker: "for two hours" parses as 2 minutes, or an unclear length becomes a default block.
### Clearing history
- AC-005: History and the pending draft are empty after `thread_end`, `stop` and `ptt_cancel`; a `hush` keeps them; the next turn after a clear routes exactly like a first turn.
  - evidence: voice_rs/tests/multi_turn/main.rs "history clears on thread end stop and cancel and survives a hush"
  - breaker: Words from a closed thread leak into the next one, or a cancel leaves a half-built block.
- AC-006: History holds at most the last 12 turns, matching the pill's thread; the oldest turn is dropped first.
  - evidence: voice_rs/tests/multi_turn/main.rs "history keeps only the last twelve turns"
  - breaker: History grows without end and the prompt passes the GLiDE 12 second worker limit.
- AC-007: The existing context rules still hold.
  - evidence: voice_rs/tests/conversation/main.rs "context_is_kept_after_a_hush_and_empty_after_a_stop_a_tap_or_a_closed_thread"
  - breaker: The new history store breaks the old hush and stop behavior.
### Safety
- AC-008: Once a block is applied, a follow-up that loosens it (shorter, fewer sites, turn off) goes through `core::allow_edit` and is refused while sealed; a follow-up that tightens it (longer, more sites) is allowed.
  - evidence: voice_rs/tests/multi_turn/seals.rs "follow ups that loosen a sealed block are refused and tightening is allowed"
  - breaker: "Actually make it one hour" quietly shortens a sealed block.
- AC-009: With empty history the router prompt is byte-identical to today, so every recorded verdict and routing result stays the same.
  - evidence: voice_rs/tests/multi_turn/main.rs "an empty history routes exactly like today"
  - breaker: The history code changes the first-turn prompt and moves verdicts.
- AC-010: `daemon/src/page_facts.rs` and every file under `src/blocker-extension/` are unchanged, Maeve's replies hold no em or en dash, and every code file this contract adds or changes has at most 350 lines, snake_case names for new Rust files and at most 8 code files per folder.
  - evidence: voice_rs/tests/multi_turn/main.rs "facts blob and blocker extension are untouched and layout rules hold"
  - breaker: The work edits the Facts Blob or the extension, grows `replies.rs` (308 lines after the Kroko swap) past 350, or adds a dash to a reply.

## Derived checklist
- D-1: follow-up fills the pending draft -> criterion:AC-001
- D-2: corrections replace, not add -> criterion:AC-002
- D-3: adding a site keeps the draft -> criterion:AC-003
- D-4: unknown lengths are asked, never guessed -> criterion:AC-004
- D-5: history clears on thread end, stop and cancel -> criterion:AC-005
- D-6: history size is capped -> criterion:AC-006
- D-7: seals stay fail-closed -> criterion:AC-008
- D-8: first-turn routing is unchanged -> criterion:AC-009
- D-9: protected paths and dash rule -> criterion:AC-010

## Edge cases
- A follow-up with no pending draft ("make it three hours" as the first turn) -> AC-004
- `ptt_cancel` in the middle of building a draft -> AC-005
- A 13th turn in one thread -> AC-006
- "Actually make it one hour" on a sealed block -> AC-008
- Follow-ups for custom rules or schedules -> out-of-scope: this contract covers block site and length only

## Out of scope
- Follow-ups for anything other than a block's sites and length.
- Changes to the Facts Blob, `src/blocker-extension/`, or the parked `gardener-blocked-scene` work.
- Any speed target for the router; the Speed Lab owns model speed.
- Keeping history after the thread closes.

## Decisions
- Feed earlier turns to GLiDE as state through `route_turn_with_state` | it already exists and uses the `Context:` block of the prompt | REVERSIBLE
- Cap history at 12 turns | matches the pill's `MAX_TURNS` | REVERSIBLE
- No time expiry for history; only thread end, stop and cancel clear it | the thread is the conversation | REVERSIBLE
- New code in a new `voice_rs/src/dialog/` folder | `voice_rs/src/` is full and `replies.rs` and `main.rs` are near 350 lines | REVERSIBLE
