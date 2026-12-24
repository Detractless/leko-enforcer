# Queue model-list-look: decisions

Date: 2026-12-24. Four contract drafts, built in this order. No app code has been changed. Updated the same day for your pick of C (points 5, 9 to 13, 16 and 17).

| # | Contract | Points | What it does |
|---|---|---|---|
| 1 | `local-cloud-look.md` | 11 | The list under the model name says "Local" and "Cloud via CLI", with one thin line between the two groups. |
| 2 | `settings-back-arrow.md` | 10 | Settings gets the back arrow. A click on an empty spot does nothing. A hold on the top row shuts Settings. |
| 3 | `model-remove.md` | 15 | The voice service can take a model off the list. A download goes to the Trash. |
| 4 | `model-row-options.md` | 17 | A right-click on a model opens that model's own page, with "Get info" and "Remove". |

Typing the one line at the bottom approves everything on this page. To change one, name its number first.

## What I found while writing the contracts

- **"Local" does not mean nothing leaves the Mac.** When Instant is unsure, a helper step asks Claude, and it is on by default (`docs/spec/teacher_policy.toml:23`, call at `voice_rs/src/replies.rs:181`). So no text in the app will say "nothing leaves this Mac". The picture I showed said that for Instant; that note was wrong and is fixed.
- **A picked downloaded model can lose its place.** The code that hides, shows and sets up models knows only the four built-in models and reads any other pick as Instant (`voice_rs/src/model_choice/model_actions.rs:52-59`, `chosen_model.rs:31`). I read this in the code and did not run it. Piece 3 starts with a test that shows it and then fixes it (see 22).
- **A click on the top bar of Settings goes back because every empty spot does.** A press on any spot of a page that is not a row shuts or steps back (`ui/src/native/app.rs:235`). On Models the whole top row is the back button. Piece 2 changes both.
- **A right-click has no place today.** It only asks "is it on the bar?" and opens Settings (`app.rs:245`). Piece 4 adds where it landed.
- **Nothing in the app can remove a model's folder today,** and nothing moves files to the Trash. Piece 3 adds one small Trash step.
- **The Trash step needs no new package.** The Foundation package it needs is already in `Cargo.lock`. Not built yet, so this is a reading, not a result (see 24).
- **Tight files:** `card_layers.rs` 347, `thread/corner_menu.rs` 346, `app.rs` 345, `voice_rs/src/main.rs` 348 (limit 349). Four folders are at 8 files, so new code goes in two new sub-folders.
- **Not checked:** a real move to the Trash, and what exactly a picked tool is sent. No test was run for this page.

## What changed since the picture

- You picked C: the list moves away and the model gets its own page. The picture file now draws C as the build.
- Two rows on that page: "Get info" and "Remove".
- "Get info" opens a small page of its own, titled "Info", with three lines (see 13).
- Instant's info lines read "Local", "Ready", "Runs on this Mac".
- A tool's third line reads "Your message is sent to Gemini" (the tool's name).
- The model's page opens from the Models page only, not from the list under the model name.
- For the last working model "Remove" is dimmed. It is not hidden.

## Decisions you already approved

1. The hints say "Local" and "Cloud via CLI". "not set up" stays. "Cloud via API" comes with the API key build.
2. The spoken line becomes "That needs a local model. Open Models to get one."
3. Settings gets the same back arrow as Models. A click on the empty top row does nothing. A hold there shuts Settings.
4. One thin line between local and cloud models, plus the hint words. No new colours.
5. Changed on your word: a right-click removes nothing. The list moves out of the way and the model gets its own page (your pick, C).
6. A removed download goes to the Trash. Nothing is deleted for good.
7. Instant can leave the list. It stays the safety net and keeps its files.
8. The show and hide switch stays, next to "Remove".

## New details, with my pick (approved by the same line)

9. **The model's own page (your pick, C).** A right-click on a model swaps the Models list for a page with the back arrow and the model's name on top, then "Get info", a line, and "Remove". The bar gets shorter to fit: 119 points.
10. **Two rows.** "Get info" and "Remove". Why: a third ("Set up", "Stop download") would repeat what the mark at the end of the row on Models already does.
11. **"Remove" acts on one click and steps back to Models.** No "are you sure?". Why: the right-click and then "Remove" are already two steps, and a download can be put back from the Trash.
12. **"Remove" is red, like "Exit".** This widens your earlier rule that red is only for "Exit". The Models page itself stays all gray.
13. **"Get info" opens a small page titled "Info"** with three lines: the kind, the state ("Ready", "Not downloaded", "Downloading", "Not set up"), and where the message goes. Why a page: the small arrow on the row is the bar's sign for "opens a page", and nothing has to slide. The cost: it is the fourth page deep (Settings, Models, the model, Info).
14. **The last working model.** "Remove" is dimmed and does nothing. A model that is hidden or not ready can always be removed.
15. **The list under the model name is left alone.** A right-click there still opens Settings.
16. **Going back.** The arrow with the name, Esc and the Left arrow key step back one page: Info to the model, the model to Models, at the place the list was scrolled to. A hold on the top row or a click outside the bar shuts everything.
17. **Keys.** Right arrow on a lit model opens its page, Up and Down move between "Get info" and "Remove", Return or Space acts.
18. **Empty clicks do nothing on every page,** not only on Settings. A hold on the top row shuts every open page, also from Models. Esc and a click outside the bar work as today.
19. **The back button is the arrow and the word together,** the full height of the top row, plus 8 points after the word. Why: a 6 point arrow alone is too small to hit.
20. **Removing Claude, Gemini or Codex only takes it off the list.** The tool stays installed and signed in. "Add model" lists it again and brings it back with one tap and no download.
21. **Removing Claude from the list does not stop the helper step** that asks Claude when Instant is unsure. I leave that step as it is in this build. Why: it has its own setting, and changing it is a separate choice.
22. **The lost-place fix is part of piece 3.** Downloaded models count when the app checks for the last working model, and a pick on a downloaded model stays put when another model is hidden, shown or removed.
23. **Earlier approved points this build replaces:** the hint "sends your message to Claude" (`model-strip` AC-006), the spoken line "That needs a model on this Mac" (`models-page` AC-025), "a press on the title goes back" (`settings-rows` AC-005, `models-page` AC-004), "removing a model is not in this build" (`models-page`, `model-download`), and "red only for Exit" (`settings-rows`). One old test is renamed, and the guard that counts renamed tests allows two in place of one.
24. **No new package.** If the Trash step cannot be built with what is there, the queue stops and asks you.
25. **The settings file gains one list, `removedModels`.** Older settings files load as before. No file is deleted by this build.

## After the queue is built

Four stops, each needing your yes:

1. Real pictures drawn by the app (the list with the line, Settings with the arrow, the model's page, the Info page; dark and light) for you to look at.
2. The on-screen tests, once. They take over the screen for a few minutes.
3. One hand check of the real Trash step, with one empty folder made for it.
4. The install on this Mac, with a backup kept.

Not in this build: API keys, models by Hugging Face name, models from a file on this Mac, the harness and the local-model test. They are in the plan as the next build.

## Line to type

```
/contract queue open model-list-look
```
