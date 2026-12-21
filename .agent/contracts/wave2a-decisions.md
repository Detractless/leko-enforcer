# Wave 2A decision page (queue `wave2a`, drafted 2026-12-14 at edd55e0)

Queue order:
1. `usage-day-store` (12 criteria)
2. `usage-qa-and-card` (12 criteria)
3. `quick-add-this-tab` (8 criteria)

The real contract validator reports 0 problems on all 3 drafts. The queue is drafted but not opened.

## Already approved (from wave2-probe-and-decisions.md)
- **D1:** one `usage-days/YYYY-MM-DD.json` per local day, kept 35 days, with separate `apps` (bundle id + name) and `sites` (domain without `www.`) maps. The Mac total is `sum(apps)`.
- **D2:** the per-rule enforcement counters stay as they are. The day files feed only Q&A and the card.
- **D3:** the daemon keeps the last evaluated domain in memory and serves it on `/api/active-site`, with no age expiry. `evaluations.jsonl` rotates at 5 MB.
- **D4:** write `usage-state.json` when it changed, at most every 30 s, and at once on a limit trip, at rollover and on a clean stop.
- **D5:** `spent`, `top` and `left` answers, with 0 Teacher calls, plus the visual phrases that open the card.
- **D6:** a `usage_card` in `card_shell::compose()`, with the `[ Today | 7 Days ]` and `[ Websites | Apps ]` toggles, top 5 rows, the 7-day strip, the limits section and the `chart` settle icon.
- **D11:** one-shot phrases "Block this tab / site for a length", "Block this tab" and "Add this site / tab to Social". The extension stays untouched until Wave 3.
- **D12:** `--min-free-mb 5000` (stored in the queue), `CARGO_BUILD_JOBS=2`, an isolated `CARGO_TARGET_DIR` deleted at the end, and the layout caps.
- **First step:** split `word_checks.rs` into `word_checks/{approved_sentences,reply_text,layout_rules}.rs`.

## New choices in the drafts (one recommended answer each)
| # | Choice | Recommended | Why |
|---|---|---|---|
| N1 | Should the 2 s per-tick cap and the lock/sleep skip also apply to the rule counters? | **Yes** | "Time left" and the card always agree |
| N2 | How should `cli` and `voice_rs` call `/api/active-site`? | **A plain `std::net::TcpStream` GET, 300 ms timeout, address from `LEKO_DAEMON_ADDR`** | `--offline --locked` builds can't add an HTTP crate, and tests can use a fake daemon |
| N3 | How should a locked screen be detected? | **`CGSessionCopyCurrentDictionary` → `CGSSessionScreenIsLocked`, read on the existing tick** | no new process; sleep is covered by the 2 s cap |
| N4 | When does a site count a new "open"? | **When its domain changes, or the browser returns to the front after more than 5 s away** | the same 5 s rule that sessions use |
| N5 | What does "What did I use most?" say? | **The top 3 apps plus the top site** | one breath, and browser time is never counted twice |
| N6 | What does the settle text follow? | **The view on screen when the turn is archived** | "Showed 7-day usage." if the user switched |
| N7 | When does "this tab" find a browser? | **A browser is the front app, or was the last front app before the pill** | talking to the pill can bring it forward |
| N8 | What schedule does "for an hour" make? | **Exactly what `ask_schedule` builds for that length today** | one meaning everywhere |
| N9 | What happens when the same quick-add is said twice? | **No second rule; Maeve says when the existing one ends** | no duplicates from repeats |
| N10 | How is a corrupt day file handled? | **It is renamed with a `.corrupt-` plus unix-time suffix, logged once, and a fresh day started** | nothing is overwritten, and other days are safe |

## Caps the build must respect (from the probe)
- **Folders already at 8 files:** `core/src/services`, `daemon/src`, `ui/src/native`, `voice_rs/src`, `voice_rs/tests`, `voice_rs/src/dialog/candidates`. New code goes into subfolders: `core/src/services/usage_days/`, `daemon/src/site_routes/`, `daemon/src/live_cache/`, `voice_rs/src/dialog/usage_answers/`, `ui/src/native/inline_rules/usage_card/`.
- **Files near the cap:**
  - `cli/src/services/usage_tracker.rs` (347 lines) and `enforcement_loop.rs` (338) take only small hooks.
  - `card_flow.rs` (349 lines) gains 0 lines.
  - `daemon/src/evaluate.rs` (341 lines): the rotation code goes in a new file.

## Before `/contract queue open wave2a`
- **Disk:** free space is **4.2 GB** (it was 8.1 GB earlier today), which is below the 5,000 MB floor. The queue won't advance until about 1 GB is cleared. I did not check what used it.
- **Branch:** the queue runs on a new `feat/wave2a` branch made from `main` at `edd55e0`, and the live app is untouched until the merge.
