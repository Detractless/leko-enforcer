# Decision page: pill-thread-and-corner-menu

Date: 2026-12-10. Read-only probe, nothing built, zero `src/` edits. Draft contract: `.agent/contracts/pill-thread-and-corner-menu.md` (24 criteria, AC-001 to AC-024). Each row has one recommended answer; reply "yes" to take all, or name the numbers to change.

## What the probe found (measured in the code)

| Area | Today | Effect on this feature |
|---|---|---|
| Card content | One question and one reply, no list (`ui/src/native/card_flow.rs:41-70`) | The thread is new code: a list of turns and a pool of bubble layers |
| Scrolling and fades | Already native: wheel scroll plus a gradient mask, 22 pt top and 26 pt bottom, no scrollbar (`card_layers.rs:271-286`). Same numbers as the old `card.css` | Fades can match exactly. Auto scroll to the newest message does not exist yet |
| Close button | 22 pt circle, 6 pt from the corner (`card_layers.rs:78-86`) | The 53 pt capsule is wider than today's 38 pt right padding, so bubbles would slide under it when scrolled |
| Window | Hugs the card plus a small margin; clicks pass through outside the card (`move_mode.rs:98-109`) | A menu drawn outside the card would be clipped and unclickable |
| Voice context | Kept in memory; `stop`, `ptt_cancel` and a new press never clear it; its 50 s expiry is never started (`voice_rs/src/main.rs:172`, `turn_context.rs:12`) | "Reset" does not exist today and must be built |
| What the model sees | Each request is routed alone. No earlier turn reaches the router (`replies.rs:176`) | See decision 1 |
| Mute, clipboard | Neither exists anywhere | Both are new |

## Decisions for you

| # | Choice | Recommended answer | Why |
|---|---|---|---|
| 1 | What "conversation context" means in this build | Build the boundary only: what is kept, what is reset, and when. The context that carries is what exists today (a pending "are you sure", the draft, the check style). Maeve will not yet understand "make it 30 minutes instead". Feeding earlier turns to the router becomes its own later contract | Changing what the router reads can change its answers and needs its own accuracy checks. This is the biggest gap between how the thread will look and what Maeve can do, so it should be a separate, deliberate step |
| 2 | Hold while Maeve is thinking about a follow-up (older replies are on screen, the new one is not) | Cancel only that unanswered follow-up: remove its bubble, keep the earlier thread and context. A hold during the first question's thinking still cancels and starts fresh | Your rule says "before any reply text is visible"; in a follow-up, reply text is visible. The common case is "I misspoke, let me say it again". A tap or `×` still wipes everything |
| 3 | Who decides cancel or continue | The pill, because only it knows what is on screen. It sends `stop` (cancel and reset) or a new `hush` (silence, keep), and a new `thread_end` whenever the card closes | The voice service never has to guess, and a hold that lands as the reply appears cannot be read two ways |
| 4 | How long an unused thread stays open after the reply ends | 30 s (today 3.5 s). Resting the pointer on the card pauses it. When it closes, the conversation resets | A follow-up needs time to read and think. Side effect: a pending "are you sure" now expires with the card instead of living forever |
| 5 | The 3 items inside `⋮` | Mute voice, Copy last reply, Move pill, in that order | Your default set; all three are buildable with no new package |
| 6 | Mute voice details | Saved across restarts (`muteVoice` in `pill-config.json`). Row reads "Unmute voice" while muted. Muting mid speech silences within 100 ms and keeps the text. Muted text appears in 260 ms at most | A mute that forgets itself on restart would surprise you with sound. The Bluetooth wake tone is let go within the usual 5 s |
| 7 | Copy last reply feedback | The row reads "Copied" for 0.9 s, then the menu closes. Dimmed when there is no reply yet | Confirms the copy without any banner text on the card |
| 8 | Move pill with a thread open | Closes the card and ends the conversation, then starts the normal move mode | The card is placed from the pill's spot. Keeping "card closed means conversation over" as the one rule avoids a thread that follows a moving pill |
| 9 | Where the menu is drawn | Inside the card, under the capsule. The card is at least 120 pt tall while the menu is open | Keeps the window the same shape, so the pill stays at 0 px drift and every row is clickable |
| 10 | Keeping bubbles clear of the capsule | The scrolling area starts just below the capsule (a 32 pt top strip, 4 pt more than today). Bubbles keep their full width | Widening the right padding instead would narrow every bubble by 27 pt |
| 11 | Thread length | 12 turns; the oldest drops off the top | Bounds memory for the 14 MB limit |
| 12 | Idle CPU gate | "No timer left once the card is closed, and at most 30 ms of CPU in 30 s (0.1 percent)" | Today's shipped pill measures 0.08 to 0.10 percent on this busy machine (`top` shows 0.0 to 0.1). A strict under 0.05 percent gate could fail for reasons outside this feature |

## Left out on purpose

- Opening the `⋮` menu from the keyboard (hold, tap, close and Esc all work without a mouse).
- Saving a thread to disk; a restart starts empty.
- Any model speed gate, and any change under `glide/src/msi/`, `src/blocker-extension/` or `~/Projects/msi-kroko-stt`.

## Build shape (for information, no answer needed)

- New pill code in `ui/src/native/thread/`, new voice code in `voice_rs/src/conversation/`. The five files near the 350 line limit (`app.rs` 348, `card_layers.rs` 344, `controller.rs` 336, `card_flow.rs` 332, `main.rs` 326) give code away instead of growing.
- New tests: 4 files in `tests/ui/native/`, `voice_rs/tests/conversation/`, and one file in `voice_rs/tests/bluetooth_output/`.
- Nothing is built until you type `/contract open pill-thread-and-corner-menu`.
