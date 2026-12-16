# Pill-and-limits decision page (queue `pill-and-limits`, drafted 2026-12-16)

Queue order:
1. `setup-step-labels` (5 criteria)
2. `page-countdown-pill` (8 criteria)
3. `site-limit-sharing` (8 criteria)

The contract checker reports 0 problems on all 3 drafts. The queue is drafted but not opened.

## Already approved by you
- The 8 general setup labels from the mockup, with no "Asked" in any of them.
- A thin floating pill in place of the circle, draggable, staying where you leave it.
- A shared-or-separate setting for rules that limit several sites.

## Choices in the drafts (one recommended answer each)
| # | Choice | Recommended | Why |
|---|---|---|---|
| L1 | Which label does the focus-timer length step get? | **"Set the hours."** | it sets how long the block runs, like a one-time length |
| L2 | What does a step with no group show? | **The old "Setting up a new rule."** | a general label beats a blank bubble |
| P1 | Pill size and look | **About 84 x 28 px, m:ss in 13 px text, a bar under it that empties, red under 1:00** | thin, still readable |
| P2 | Where is the spot remembered? | **Per site, in the extension's own storage** | Netflix and YouTube can each have their own spot |
| P3 | How is the spot stored? | **As a fraction of the window size** | stays in the same place when the window changes size |
| P4 | Keyboard moves | **Tab to focus, arrows 10 px, Shift+arrows 50 px, Home back to the corner** | usable with no mouse |
| P5 | File names | **Keep countdown-circle.js and its test names; dragging goes in a new pill-drag.js** | the closed circle contract still points at those tests |
| S1 | Default for existing rules | **Shared** | old rules, including Rule 011, keep working as they do today |
| S2 | What does it cover this round? | **Website time limits only** | visit limits and app rules can follow later |
| S3 | When is the question asked? | **Right after the limit amount, only for 2+ websites** | it is about that amount |
| S4 | Switching separate to shared mid-day | **Starts from the rule's existing shared count** | a switch never wipes or adds time |

## How the build runs
- Branch `feat/pill-and-limits`; one helper per contract; a save point after each one closes.
- Nothing goes live (daemon restart, extension reload) until the end-of-queue report.
