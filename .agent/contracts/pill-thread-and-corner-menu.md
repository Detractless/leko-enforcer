# Contract: pill-thread-and-corner-menu

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every part below is real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
The reply card becomes one running conversation: earlier user and Maeve bubbles stay visible while follow-up turns are added under them, with soft top and bottom fades and no scrollbar. A small `⋮ | ×` twin capsule in the card corner replaces the round close button and opens a 3 item menu (Mute voice, Copy last reply, Move pill), and one clear rule decides whether a hold cancels, continues or closes the conversation.

## Domains
Domains: ui, data

## Acceptance criteria

### Corner twin capsule and menu
- AC-001: The card's top right corner shows one twin capsule, 53 x 24 pt, 6 pt from the top and right edges, with `⋮` on the left, a 1 pt hairline divider and `×` on the right; the old 22 pt round close button is gone and the card draws no header text of any kind.
  - evidence: tests/ui/native/pill-native-corner-menu.test.mjs "the corner shows one twin capsule with a hairline divider and no header text"
  - breaker: The round button is still drawn, the capsule has the wrong size or place, or a label such as "Turn 2" appears.
- AC-002: Each half of the capsule lights up on its own when the pointer is over it and shows the pointing hand, the rest of the card keeps the arrow, and in dark and in light the capsule and menu use only the neutral gray palette.
  - evidence: tests/ui/native/pill-native-corner-menu.test.mjs "each half lights up alone and shows the hand, in dark and in light"
  - breaker: Both halves highlight together, the hand shows over the card body, or a tinted color is used.
- AC-003: Clicking `⋮` opens a menu with exactly 3 rows in this order: Mute voice, Copy last reply, Move pill; the menu is drawn inside the card, all 3 rows are fully visible even on a card that is only 120 pt tall, and the pill itself moves 0 px when the menu opens or closes.
  - evidence: tests/ui/native/pill-native-corner-menu.test.mjs "the menu opens inside the card with exactly three rows and the pill does not move"
  - breaker: A row is cut off, the menu is drawn outside the window where clicks pass through, or the pill jumps.
- AC-004: Clicking `⋮` again, clicking anywhere outside the menu, pressing Esc, a new hold, or a new reply closes only the menu; the card, the thread and the conversation stay exactly as they were, and a second Esc then closes the card as it does today.
  - evidence: tests/ui/native/pill-native-corner-menu.test.mjs "outside click and Esc close only the menu and leave the thread alone"
  - breaker: Closing the menu also closes the card or wipes the thread, or the menu stays stuck open.
- AC-005: Clicking Mute voice turns the voice off at once: a reply that is being spoken goes silent within 100 ms while its text stays and finishes appearing, the row then reads "Unmute voice", and clicking it again turns the voice back on for the next reply.
  - evidence: tests/ui/native/pill-native-corner-menu.test.mjs "mute voice silences the reply at once and the row flips to unmute"
  - breaker: Speech keeps playing after the click, the card closes, or the row label does not match the real setting.
- AC-006: While the voice is muted, a reply is shown as text with no speech made and no audio process started, the text appears within 260 ms, the pill goes back to idle without a speaking phase, and a Bluetooth wake tone is let go within the normal 5 s after the reply instead of staying on until the 30 s cap.
  - evidence: voice_rs/tests/bluetooth_output/muted_reply.rs "a muted reply shows its text, plays nothing and lets the wake tone go"
  - breaker: Speech is still made, the reply text never shows, or the wake tone stays on for 30 s.
- AC-007: The mute choice survives a restart: it is saved as `muteVoice` in `pill-config.json` with a temp file and rename, a config without the key (written by an earlier version) loads with the voice on and every other key kept, and a missing, empty or corrupt config also means voice on, is reported in the log and is not overwritten.
  - evidence: voice_rs/tests/conversation/main.rs "the mute choice is saved atomically and a bad config file is never overwritten"
  - breaker: A crash during the save leaves a broken config, an old config loses its theme or anchor, or a corrupt file is replaced.
- AC-008: Clicking Copy last reply puts the full plain text of the newest Maeve reply on the clipboard, even when that reply is still appearing word by word, and the row reads "Copied" for 0.9 s before the menu closes; with no reply in the thread yet the row is dimmed and does nothing.
  - evidence: tests/ui/native/pill-native-corner-menu.test.mjs "copy last reply puts the whole newest reply on the clipboard"
  - breaker: Only the words shown so far are copied, an older reply or the user's text is copied, or an empty clipboard write happens.
- AC-009: Clicking Move pill closes the card, ends the conversation, and starts the same move mode a right click on the resting pill starts today.
  - evidence: tests/ui/native/pill-native-corner-menu.test.mjs "move pill closes the thread and starts move mode"
  - breaker: Move mode is refused because a card is open, or the card stays open and is left behind while the pill moves.

### Persistent thread
- AC-010: On a follow-up turn the same card stays open and every earlier bubble stays in place; the new user bubble and Maeve's new reply are added under them in order, a reply with a table keeps its table, and a follow-up that hears nothing adds no bubble.
  - evidence: tests/ui/native/pill-native-thread.test.mjs "a follow-up turn keeps the earlier bubbles and adds the new ones underneath"
  - breaker: The old bubbles are wiped, the order is wrong, or an empty bubble is added.
- AC-011: When the thread is taller than the card, the view glides to the newest message within 300 ms (an eased move, never a jump) and keeps the newest words in view while the reply appears; if the user has scrolled up with the wheel, the view stays where they put it until the next turn starts.
  - evidence: tests/ui/native/pill-native-thread.test.mjs "the thread glides to the newest message and follows the reply as it appears"
  - breaker: The newest reply is added out of sight, the view jumps in one frame, or it fights the user's own scrolling.
- AC-012: A thread that overflows fades softly over 22 pt at the top and 26 pt at the bottom (the same values the card and the old stylesheet used), the top fade is absent at the very top and the bottom fade at the very bottom, and no scrollbar is ever drawn.
  - evidence: tests/ui/native/pill-native-thread.test.mjs "an overflowing thread fades at the top and bottom and never shows a scrollbar"
  - breaker: A hard edge or a scrollbar shows, or a fade covers text when there is nothing more to scroll to.
- AC-013: No bubble ever touches or passes under the twin capsule: the scrolling area starts 2 pt below the capsule, so at every scroll position there is no bubble pixel inside the capsule's rectangle and at least 6 pt of clear space around it.
  - evidence: tests/ui/native/pill-native-thread.test.mjs "no bubble ever passes under the corner capsule at any scroll position"
  - breaker: A right side user bubble slides under or against the capsule while scrolling.
- AC-014: The thread keeps at most 12 turns; when a 13th turn starts the oldest turn drops off the top, and closing the card frees every bubble layer and its text.
  - evidence: tests/ui/native/pill-native-thread.test.mjs "the thread keeps twelve turns and closing the card frees them all"
  - breaker: Bubbles pile up without limit or stay in memory after the card closes.

### Cancel, continue or close
- AC-015: A hold (mouse or hotkey) while Maeve is thinking about the first question, before any reply text is on screen, cancels and starts fresh: the pill sends `stop` then `ptt_start`, the card and thread are cleared, and the new request opens a new thread with one user bubble.
  - evidence: tests/ui/native/pill-native-hold-rule.test.mjs "a hold before any reply text cancels and starts a fresh conversation"
  - breaker: The cancelled question stays in the new thread, or the hold is treated as a follow-up.
- AC-016: A hold (mouse or hotkey) once reply text is on screen, whether Maeve is mid speech, has finished or is muted, silences her and continues: the pill sends `hush` then `ptt_start`, speech stops within 100 ms, the text of that reply finishes appearing within 260 ms, every bubble stays visible during the hold, and the next request is added to the same thread.
  - evidence: tests/ui/native/pill-native-hold-rule.test.mjs "a hold once reply text is visible silences the voice and continues the thread"
  - breaker: The card closes on the press, the reply is left cut off mid sentence, or the next request starts a new thread.
- AC-017: A hold while Maeve is thinking about a follow-up cancels only that unanswered follow-up: the pill sends `hush` then `ptt_start` (never `stop`), its user bubble is removed, the earlier bubbles and the conversation are kept, and the new request takes its place.
  - evidence: tests/ui/native/pill-native-hold-rule.test.mjs "a hold during a follow-up's thinking drops only that follow-up"
  - breaker: The whole thread is wiped, or the cancelled follow-up's bubble or its late reply still shows up.
- AC-018: A quick tap (200 ms or less), a click on `×`, Esc with the menu closed, a click outside the card, an error, or the thread sitting unused for 30 s after the reply ended all close and reset: the card closes, any running turn and speech stop, the thread is cleared, and the pill sends `thread_end` so the next hold starts a new conversation; resting the pointer on the card pauses the 30 s, and a click outside the card still reaches the app behind it and is never swallowed.
  - evidence: tests/ui/native/pill-native-hold-rule.test.mjs "a quick tap, the close half and the idle timeout all close and reset"
  - breaker: A closed card comes back with old bubbles, a tap starts a recording, or the card closes while the pointer rests on it.
- AC-019: The voice service keeps and resets the conversation to match: after `hush` the next turn still has the earlier turn's context (for example a pending "are you sure" is still answerable), after `stop`, `ptt_cancel` or `thread_end` the context is empty, and every turn carries its own turn number next to the conversation number, so the late result of a cancelled follow-up is dropped without wiping the earlier context and a late result from an ended conversation can neither speak nor write into the new one.
  - evidence: voice_rs/tests/conversation/main.rs "context is kept after a hush and empty after a stop, a tap or a closed thread"
  - breaker: A stale confirmation carries into a new conversation, a follow-up loses its context, or a cancelled turn's reply appears later.
- AC-020: A hold that continues keeps the Bluetooth wake tone on for the new turn with no second stream, and a quick tap or a closed thread leaves no tone and no thread running.
  - evidence: voice_rs/tests/bluetooth_output/muted_reply.rs "a hush followed by a press keeps one wake tone and a tap leaves none"
  - breaker: The follow-up reply waits for the earbuds to wake again, or a tone stays on after the card is closed.

### Guardrails
- AC-021: The resting pill uses at most 12 MB (`phys_footprint`), at most 14 MB after 30 conversations of 12 turns each have been opened and closed, and it has 0 WebKit helper processes and 0 child processes at every point.
  - evidence: tests/ui/native/pill-native-thread-limits.test.mjs "memory stays at or under 12 MB idle and 14 MB after thirty full threads"
  - breaker: Bubble layers or text leak a little on every thread, or a helper process appears.
- AC-022: Once the card and menu are closed the pill has no timer left to run (`next_wake` is null), the mouse-down watcher for outside clicks exists only while the card or menu is open and is removed the moment they close, and the pill uses no more CPU at rest than today's pill: at most 30 ms of CPU time in 30 s.
  - evidence: tests/ui/native/pill-native-thread-limits.test.mjs "a closed thread leaves no timer behind and the resting pill stays quiet"
  - breaker: The glide, the idle timeout or the menu leaves a repeating timer that wakes the pill forever.
- AC-023: The pill's place on screen moves 0 px while the thread grows, scrolls, drops its oldest turn, and while the menu opens and closes, with the pill at the top and at the bottom of the screen.
  - evidence: tests/ui/native/pill-native-thread-limits.test.mjs "the pill stays on its exact spot while the thread and menu change the card"
  - breaker: The window resize for a taller thread or for the menu nudges the pill by a pixel.
- AC-024: Every code file this feature adds or changes has fewer than 350 lines, no folder holds more than 8 code files, no em dash or en dash appears in any source file or in any shown or spoken text, `Cargo.lock` is unchanged, and nothing under `glide/src/msi/` or `src/blocker-extension/` is changed.
  - evidence: voice_rs/tests/guardrails.rs "the thread and menu feature keeps every size, folder, dash and protected path rule"
  - breaker: A file grows past the limit, a ninth file lands in a full folder, a long dash slips into a menu label, or a protected folder is edited.

## Checklist coverage
- UI-1 (empty: no thread means no card; loading: the thinking bubble under the kept thread; error: AC-018 closes and resets) -> criterion:AC-010
- UI-2 (the hotkey hold follows the same cancel or continue rule as the mouse, and Esc closes the menu then the card in AC-004; opening the `⋮` menu itself needs a pointer, see Out of scope) -> criterion:AC-016
- UI-3 (the menu fits the smallest 120 pt card; long bubbles wrap and scroll under AC-012 and stay clear of the capsule under AC-013) -> criterion:AC-003
- DATA-1 -> criterion:AC-007
- DATA-2 -> criterion:AC-007
- DATA-3 -> criterion:AC-007

## Derived checklist
Not used: this contract has Domains ui and data.

## Edge cases
- The hold lands in the same instant the reply text appears (the pill decides from what it has actually drawn and tells the voice service with `stop` or `hush`; the voice service never guesses) -> AC-016
- A reply from a cancelled turn arrives after the thread was reset -> AC-019
- A follow-up hold hears only silence, or the answer is empty (no empty bubble, the thread stays as it was) -> AC-010
- The menu is open when a new reply arrives or a hold starts -> AC-004
- Mute voice is clicked in the middle of a spoken reply -> AC-005
- Copy last reply is clicked before any reply exists -> AC-008
- A very long reply, or a 13th turn -> AC-014
- The screen leaves only 120 pt of room for the card -> AC-003
- `pill-config.json` is missing, empty or corrupt when Mute voice is clicked -> AC-007
- The voice service or the pill restarts in the middle of a thread -> out-of-scope: the thread lives in memory only, a restart starts with no card and an empty conversation
- Bluetooth earbuds connect or drop in the middle of a thread -> out-of-scope: device changes are already covered by the closed `bluetooth-reply-audio` contract and are not changed here

## Out of scope
- Making the model understand follow-ups such as "make it 30 minutes instead". Today every request is routed on its own and no earlier turn is passed to the router. This contract builds the conversation boundary (what is kept, what is reset, and when); feeding earlier turns to the router is a later contract.
- Any model speed target or timing gate for speech to text, routing or speech. The Speed Lab owns model speed.
- Any change under `glide/src/msi/`, `src/blocker-extension/` or `~/Projects/msi-kroko-stt`, and the parked F6b blocked scene.
- Saving a thread to disk or showing past conversations after the card has closed.
- Opening the `⋮` menu from the keyboard, and arrow key movement inside the menu.
- More than 3 menu items, submenus, or settings other than Mute voice.
- Selecting text inside a bubble with the mouse.

## Decisions
- The pill decides cancel or continue and says so with `stop` (cancel and reset) or the new `hush` (silence, keep); a closed card sends the new `thread_end` | only the pill knows what is on screen, so the voice service never has to guess | REVERSIBLE
- The voice service keeps the conversation in memory with a conversation number that every reset bumps | closes today's gap where a late turn could write into the next conversation, with no disk format to migrate | REVERSIBLE
- "Conversation context" in this build is the existing turn context (pending confirmation, draft, check style), now cleared on every reset | the router does not read earlier turns today and changing that is out of scope | REVERSIBLE
- The pill builds the thread from the `thinking` (with query) and `reply_card` messages it already gets | no change to the message format between the two programs | REVERSIBLE
- The menu is drawn inside the card and the card is at least 120 pt tall while it is open | the window hugs the card, so a menu outside it would be clipped and clicks would pass through | REVERSIBLE
- The scrolling area starts below the capsule (a 32 pt top strip, 4 pt more than today) instead of widening the right padding | bubbles keep their full width and can never slide under the capsule | REVERSIBLE
- The thread closes itself 30 s after the reply ended, in place of today's 3.5 s | a follow-up needs time to read and think, and an open card is what keeps the conversation alive | REVERSIBLE
- The thread holds 12 turns | bounds memory for the 14 MB limit while covering any normal exchange | REVERSIBLE
- Mute voice is saved as `muteVoice` in `pill-config.json`, written by the voice service | it already writes that file with a temp file and rename, and the pill already watches it | REVERSIBLE
- Muted text appears with the existing fast reveal (260 ms at most) | reads as instant without a hard pop | REVERSIBLE
- Move pill ends the conversation | the card is placed from the pill's spot, and "card closed means conversation over" stays one simple rule | REVERSIBLE
- Copy uses the system clipboard through the AppKit bindings the pill already links | no new package, `Cargo.lock` stays unchanged | REVERSIBLE
- A long user bubble keeps today's 105 character cut with its Show more tab on the newest user bubble only; older user bubbles show their cut form | one tab to hit test instead of twelve | REVERSIBLE
- New pill code goes in `ui/src/native/thread/` and new voice code in `voice_rs/src/conversation/` | `ui/src/native/` has one free slot, `voice_rs/src/` is pinned at 8 files, and `app.rs`, `card_layers.rs`, `controller.rs`, `card_flow.rs` and `main.rs` are all within 24 lines of the limit | REVERSIBLE
- Idle CPU is gated as "no timer left and at most 30 ms in 30 s" | today's shipped pill measures 0.08 to 0.10 percent on this busy machine, so a stricter gate would fail for reasons outside this feature | REVERSIBLE
