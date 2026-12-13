# Contract: footer-questions-and-app-discovery

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
Every question Maeve asks really opens, with its buttons on screen, and stays answerable while those buttons are showing. Natural answers like "an app" always land, lists longer than the chip row show visible, clickable `‹` / `›` chevrons, and no click is ever dropped silently. Covers audit Bugs 1, 2, 3, 5, 11 and 12, plus the "open question first" rule from Bug 7 (`/tmp/teacher-flywheel-live-audit.md`).

## Domains
Domains: ui
Verify-Timeout: 3600

## Acceptance criteria
- AC-001: "I would like to create a rule.", "Make a new rule", "Add a rule" and "Set up a rule" (no target named, no word "block") open `ask_target_kind`: the frame's open node is `ask_target_kind`, the reply card's footer has node `ask_target_kind` and the 3 options Apps, Websites and Whole Device, and the next turn "An app." opens `ask_app_kind`.
  - evidence: voice_rs/tests/setup_dialogue/open_questions.rs "a create sentence without block opens the target question with its buttons"
  - breaker: `seal_gate::create` returns `node_say("ask_target_kind")`, so the question is spoken with no buttons and "An app." goes to the general router.
- AC-002: No reply ever speaks a question node's `say` text without opening that node: for every phrase in the test's create and change list, whenever the reply equals a node's `say`, the frame's open node and the footer node are that node; and no `.rs` file under `voice_rs/src` calls `node_say` with a node that has options.
  - evidence: voice_rs/tests/setup_dialogue/open_questions.rs "a question is never spoken without being opened"
  - breaker: a second orphan `node_say("ask_…")` call is added later and the target question loses its buttons again.
- AC-003: A create sentence that names the target kind skips straight to that kind's question with its buttons open: "I would like to create an app rule" opens `ask_app_kind` (Specific Apps, Allow-Only Apps); "create a website rule" opens `ask_website_kind` (4 options); "create a whole device rule" and "create a device rule" open `ask_device_action`.
  - evidence: voice_rs/tests/setup_dialogue/open_questions.rs "a create sentence that names the kind opens that kind's question"
  - breaker: "create an app rule" still asks "What target should I use?" and makes the user say "app" a second time.
- AC-004: While `ask_target_kind` is open, each of "app", "an app", "apps", "application", "an application", "website", "a website", "websites", "site", "a site", "whole device", "device", "the device", "mac", "my mac", "computer" and "whole computer" picks the matching option (Apps, Websites or Whole Device).
  - evidence: voice_rs/tests/setup_dialogue/open_questions.rs "every natural target answer picks its option"
  - breaker: `hears` keeps only `["apps", "app"]` / `["websites", "website"]`, so "application" and "site" fall to the router.
- AC-005: While `ask_target_kind` is open, "What targets can I pick?", "What targets do I have?" and "What are my options?" get a reply naming the 3 target kinds, and `ask_target_kind` stays open with the same 3 buttons; with no question open, "What targets can I pick from?" and "What kinds of targets are there?" get the same reply and open `ask_target_kind`.
  - evidence: voice_rs/tests/setup_dialogue/open_questions.rs "asking what targets there are lists the three kinds and keeps the question open"
  - breaker: "What targets do I have?" during the question is routed to `list_rules` and the question closes, as in turn 6 of the audit.
- AC-006: An open question is answered before the learned playbook: with a Live, priority learned entry for "an app" (abstain) and one for "list the targets of my current rules" (route) in the test playbook, "An app." while `ask_target_kind` is open picks Apps, and no playbook id is logged for that turn.
  - evidence: voice_rs/tests/playbook/open_question_first.rs "an open question beats every learned entry"
  - breaker: a learned entry's pattern is matched before `before_route`, so a Teacher entry can hijack the answer to an open question.
- AC-007: A question with buttons stays answerable for 15 minutes after it opens (`QUESTION_TTL_SECS = 900`): with a test clock, a pick at 14 min 59 s lands and a pick at 15 min 1 s does not; turns with no question open keep the 50-second context expiry.
  - evidence: voice_rs/tests/setup_dialogue/open_questions.rs "an open question lasts fifteen minutes and plain context still lasts fifty seconds"
  - breaker: the 50-second context expiry also closes open questions, so a pick made after writing a rating note is dropped (audit turn 18).
- AC-008: Every footer payload with a node carries `ttl_s`, the seconds left before that question expires; the pill removes that footer's buttons when `ttl_s` runs out, and any turn that finds its question expired sends the empty footer before its reply.
  - evidence: ui/src/native/footer/payload.rs "a footer's buttons disappear when its time runs out"
  - breaker: the voice side forgets the question but the pill keeps showing its chip, so a dead button stays on screen.
- AC-009: A footer pick for a node that is not open is never dropped silently: for a node marked `replay = true` in `maeve.toml` (`ask_term`, `ask_target_kind`, `ask_app_kind`, `ask_website_kind`, `ask_device_action`) the node is reopened and the pick gets the same reply as an in-time pick; for any other node Maeve says `general.timed_out` and the empty footer is sent; both write one decision row.
  - evidence: voice_rs/tests/pill_footer_bridge/stale_picks.rs "a late pick is replayed or answered and never ignored"
  - breaker: `text_turn::run` returns `Ok(None)` for a stale node, the turn ends as `TurnResult::Ignored`, and the user sees nothing happen.
- AC-010: In the real pill composer layout (`composer_layout_for`, the one `footer_click` uses), a footer with more than 4 options draws a `‹` cell, the current option's chip "label n/N" and a `›` cell; clicking `‹` / `›` moves to the previous / next option with wrap-around (1/6 back goes to 6/6), and clicking the chip picks the option it shows.
  - evidence: ui/src/native/footer/app_discovery/chevron_row.rs "a long list shows clickable chevrons around the current chip"
  - breaker: chevrons exist only in the unused `select_layout`, so the pill still shows one "Rule 1/6" chip with no way to move by mouse.
- AC-011: A footer with 3 or 4 options whose chips do not all fit the card width switches to the chevron row instead of dropping chips; at card widths 280 and 600 points no option is ever missing from what the user can reach by mouse.
  - evidence: ui/src/native/footer/app_discovery/chevron_row.rs "chips that do not fit switch to chevrons and none are dropped"
  - breaker: the chip loop's `break` silently hides the last options when labels are long.
- AC-012: Arrow keys, the scroll wheel and letter-jump still move through a long list exactly as before, and the chevron cells and the keys move the same counter.
  - evidence: ui/src/native/footer/app_discovery/chevron_row.rs "keys wheel and chevrons move the same counter"
  - breaker: the chevrons keep their own index, so after a key press a click picks a different option than the one shown.
- AC-013: The empty footer `{node: null, options: []}` clears and hides the footer and logs nothing; a footer with options but no node still logs one "footer ignored: no node" line.
  - evidence: ui/src/native/footer/payload.rs "an empty footer clears quietly"
  - breaker: `parse` checks for the node before checking for options, so every normal reply logs an error (95 lines in the live log).
- AC-014: On screen, the terms menu ("What terms can you explain?") shows `‹`, "Rule 1/6" and `›`; clicking `›` shows "Target 2/6", and clicking that chip answers "What is a target?".
  - evidence: tests/ui/native/cards/pill-native-footer-chevrons.test.mjs "the terms menu shows chevrons and next moves to target"
  - breaker: the headless layout test passes but the window code never draws or hit-tests the chevron cells.
- AC-015: A reply from `before_route` (for example the presence reply to "Hello, is anyone there?") is spoken once and returned as the turn's speech, the same as a router reply, so the pill gets a reply card for it.
  - evidence: voice_rs/tests/multi_turn/presence_reply.rs "a presence reply is spoken and carded like any reply"
  - breaker: a later change returns early from `before_route` without speaking, and "Hello, is anyone there?" gets silence (audit Bug 12, not reproduced today).

## Checklist coverage
- UI-1 -> criterion:AC-013
- UI-2 -> criterion:AC-012
- UI-3 -> criterion:AC-011

## Edge cases
- A footer with 0 options sends the empty footer and shows no footer at all -> AC-013
- A footer with exactly 1 or 2 options shows plain chips with no counter and no chevrons -> AC-011
- A list of exactly 5 options is the smallest that shows chevrons -> AC-010
- The 122-option app list wraps from 122/122 forward to 1/122 and from 1/122 back to 122/122 -> AC-010
- A pick arrives after `reset()` cleared the conversation -> AC-009
- "Create a rule for Vivaldi" names the target, so no question opens and the rule is drafted as today -> AC-003
- A replayed `ask_app_kind` pick arrives after the draft it belonged to was dropped: it starts a fresh draft -> AC-009
- A question expires while the card is collapsed -> AC-008
- Two quick clicks on `›` before the next frame draws move two steps, not one -> AC-012

## Out of scope
- A graph or table view of rules (requested in the turn 1 note); a later feature.
- New target kinds or new question nodes beyond the `hears`, `replay` and wording changes named above.
- A voice-side timer that clears buttons on its own; the pill clears them from `ttl_s` instead (decision D2).
- Teacher, catalog, rule-name and wording fixes; those are in `flywheel-catalog-and-wording`.

## Decisions
- D1: An open question with buttons lasts 900 seconds; other context keeps 50 seconds | the user rates and writes notes for over a minute, and the 50 s limit was made for follow-up context, not for buttons | REVERSIBLE
- D2: The pill clears a question's buttons when the footer's `ttl_s` runs out; the voice side also sends the empty footer whenever it finds a question expired | `main.rs` is at 348 of 350 lines, so a voice-side timer has no room, and the pill already redraws on a tick | REVERSIBLE
- D3: Which nodes replay a late pick is a `replay = true` key on the node in `maeve.toml` | keeps the list in the editable spec, not hidden in code | REVERSIBLE
- D4: Chevrons show for more than 4 options, or for 3–4 options whose chips do not fit | matches `CHIP_ROWS = 4` and fixes the silent `break` | REVERSIBLE
- D5: With no question open, "What targets do I have?" lists the targets of the current rules (for example "Vivaldi and Anki"), not the rule names; "What targets can I pick / what kinds" lists the 3 kinds and opens the question | "do I have" asks about existing rules, "can I pick" asks about choices | REVERSIBLE
- D6: The real node names are `ask_app_kind` and `ask_website_kind` (the request said `ask_app_mode` / `ask_site_mode`) | those are the nodes in `maeve.toml:973` and `:991` | REVERSIBLE
- D7: New code goes in new files where the old ones are full, each path checked against the plan gate's folder rules (this contract's name shares "footer" and "discovery" with the folders): `voice_rs/src/conversation/footer/target_kind.rs` and `voice_rs/src/conversation/footer/stale_pick.rs` (folder 7 of 8 with `mod.rs`), `ui/src/native/footer/app_discovery/chevron_row.rs` (folder 2 of 8; `ui/src/native/footer/` is already 8 of 8 with `mod.rs`); `main.rs` (348) and `replies.rs` (341) get 0 new lines, `layout.rs` (328) and `mode.rs` (320) at most 15 each | the 350-line cap | REVERSIBLE
