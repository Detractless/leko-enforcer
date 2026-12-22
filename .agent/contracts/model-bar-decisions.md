# Queue model-bar: decisions

Date: 2026-12-22. Three contract drafts, built in this order. No app code has been changed.

| # | Contract | Points | What it does |
|---|---|---|---|
| 1 | `pill-probes-png.md` | 4 | Moves the picture writer into its own file. |
| 2 | `model-strip.md` | 18 | The bar: top strip, lists inside the bar, capsule removed. |
| 3 | `model-choice.md` | 16 | The picked model decides each message; the choice is saved. |

Typing the two lines at the bottom approves everything on this page. To change one, name its number first.

## What I found while writing the contracts

- **Piece 1 is a move, not new work.** The picture writer and its test already exist inside `ui/src/pill_probes/render_check.rs:175` and `:283`. They only sit in the wrong file.
- **A tool can pick from 6 actions, not from everything Instant knows.** The list is at `voice_rs/src/teacher/prompt.rs:43`: change a rule, look at rules, ask what the app can do, explain a word, coaching, and general help. Anything else goes to Instant. This narrows decision 4 (see 9).
- **More than the message leaves the Mac.** The request also holds a short summary of active rules, the local time and weekday, and the names of running and mentioned apps (`prompt.rs:48-60`). Decision 5's hint stays "sends your message to Claude"; the full list is written in the contract.
- **Spoken and typed messages share one step** (`voice_rs/src/replies.rs:89` and `:109`), so the picked model applies to both.
- **Four files are at the size limit:** `replies.rs` 348, `main.rs` 348, `footer/mode.rs` 345, `footer/layout.rs` 343 (limit 349). Each gets a small move-out first.
- **Not checked:** what the Gemini tool (`agy`) needs to be signed in, and how long a real tool takes per message. No real tool was started.

## Decisions you already approved

1. Drop `thread-corner-column` (reason: "capsule replaced by the bar strip"). Its unpaid picture-writer point becomes piece 1. On-screen tests run once, at the end.
2. The three-dots menu opens inside the bar like the model list. One list at a time. Nothing floats.
3. Models listed: Instant, Claude, Gemini, Codex. A tool not found on this Mac is dimmed, says "not set up", and cannot be picked.
4. An outside model only picks one of the app's own actions. No free chat. It never writes files.
5. The row's hint says "sends your message to Claude".
6. A slow or failing tool: after 8 seconds Instant answers, and the reply says so in one short line.
7. The choice is remembered after a restart. A new install starts on Instant.
8. Picked-model turns do not count against the Teacher's daily limit and save no learned answers.

## New details, with my pick (approved by the same two lines)

9. **No usable pick from the tool.** When the tool answers but picks nothing the app can act on, Instant decides quietly, with no extra line. The "Instant answered" line is only for a slow or failed tool. Why: a line on every such turn would be noise.
10. **Answers to a waiting question stay with Instant.** If Maeve asked "Turn off News?" and you say "yes", the tool is not asked. Why: the tool has no context for short answers.
11. **Words of the fallback line:** "Claude took too long, so Instant answered." and "Claude did not answer, so Instant answered."
12. **Icons:** a bolt for Instant and the same plain spark for Claude, Gemini and Codex. No brand logos.
13. **The capsule's top band shrinks from 32 to 6 points,** so the chat starts 26 points higher.
14. **No file is deleted.** The capsule's drawing file is renamed and rewritten as the strip's drawing file.
15. **Old bar points replaced:** the 40 point bar and the capsule points of the dropped contract (its AC-013, AC-016, AC-017) are replaced by the new bar. Everything else from that build stays and its 173 fast tests keep running.

## After the queue is built

Three stops, each needing your yes, as promised before:

1. Real pictures drawn by the app (the four states, dark and light) for you to look at.
2. The on-screen tests, once. They take over the screen for a few minutes.
3. The install on this Mac, with a backup kept.

## Lines to type, in this order

```
/contract drop thread-corner-column --reason "capsule replaced by the bar strip"
/contract queue open model-bar
```
