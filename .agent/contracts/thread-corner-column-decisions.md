# Decision page: thread-corner-column

Date: 2026-12-22. Nothing is built yet and no app code was touched. Draft contract:
`.agent/contracts/thread-corner-column.md` (26 criteria, AC-001 to AC-026). The look is the mock-up you
approved: `usage-card-design/thread-look/see-through-thread.html`.

Each row has one recommended answer. Typing `/contract open thread-corner-column` takes all of them.
To change one, name its number before you open.

## What changed since the plan you approved

| # | Plan said | What I measured after | Now |
|---|---|---|---|
| A | The work starts from the main version | The pointing-words fix already changed 10 pill files this work also changes (659 lines added, 184 removed) | It builds on top of that fix. See decision 1 |
| B | Both folders have room for a new file | `ui/src/native/`, `thread/` and `footer/` each hold 8 code files, which is the limit | New code goes in 2 new folders. No answer needed |
| C | The corner menu has 3 rows | It has 1 row (Mute voice). It fits a 340 wide column as it is | No change needed |
| D | Rule cards, usage card and viewer were unread | Rule cards fit 316 wide as they are. The picker, the usage card and the viewer do not | See decisions 7, 8 and 9 |
| E | Real pictures come from the app's drawing code | That code can draw, but nothing in the app can save a picture file | A small picture writer is added, with no new package |

## Decisions for you

| # | Choice | Recommended answer | Why |
|---|---|---|---|
| 1 | What the work is built on | On top of the pointing-words fix, not the main version | Starting from main would redo or clash with the 10 files above. The cost: when this is joined into the main version later, the pointing-words fix comes with it |
| 2 | Which corner | Bottom right. One new setting, `threadCorner`, switches it to `bottom-left` | Matches the mock-up. A wrong value is refused and nothing is saved |
| 3 | The pill is in the column's corner | The column never covers the pill. It sits 8 above a pill that is low on the screen, and stops 8 below a pill that is high | Today's default pill place (bottom centre) is not in the way on a normal screen, so most of the time nothing moves |
| 4 | Gaps between bubbles | See-through, but they still take clicks and scrolling | Scrolling then works anywhere in the column. Click-through gaps can be added later with no layout change |
| 5 | How "thinking" shows | The pulsing text only | Today the box outline also changes color. With no box there is no outline, and the pill already shows thinking |
| 6 | Thumbs | Under the last reply only | Four thumbs rows clutter a 340 wide column. The cost: an earlier reply cannot be rated once a newer one exists |
| 7 | Rule picker (two columns of 252 today) | One column, 316 wide | Two columns need 512 and cannot fit |
| 8 | Usage card (list beside ring today) | The ring moves under the list | Side by side needs about 460 |
| 9 | Rules viewer (list beside details today) | List on top, details of the picked rule under it | Side by side needs about 480 |
| 10 | Tallest column | 640 (today's box stops at 560), shorter on a small screen | A narrower column needs more height for the same chat. It still covers about one third of what today's box covers |
| 11 | When the new build goes on your Mac | Only after you have seen real pictures of the new column, drawn by the app's own code, and said yes. A backup of the current app is kept | Decisions 7, 8 and 9 were not in the mock-up, so you see them first |
| 12 | On-screen tests | I update the 4 on-screen test files and run them once at the end. They take over your screen for a few minutes, so I ask right before | The contract's own proof is 26 fast tests that need no screen |

## Left out on purpose

- Click-through gaps, a tint or blur behind the column, and see-through bubbles.
- A top corner, dragging the column, resizing it by hand, and a menu row to switch the corner.
- Any change to the pill, to what Maeve says, or to the voice service.
- Joining this work into the main version. That needs its own yes.

## Risks

1. The viewer, the usage card and the picker get new layouts that you have not seen. The pictures in
   decision 11 show them before anything is installed.
2. The window that holds the pill and the column gets larger when they are far apart. Clicks still
   pass through outside the pill and the column (AC-006). Memory at rest is checked in the on-screen run.
3. 9 pill files are within 21 lines of the 349 line limit. Larger additions go into the new folders.
4. `ACTIVE.md` and `features.json` hold changes that are not mine. I add only my own lines and save only those.

## Build shape (for information, no answer needed)

- New folders: `ui/src/corner_column/` (sizes and placement, no drawing) and
  `ui/src/native/thread/column_parts/` (drawn backings). New file: `ui/src/pill_probes/png_writer.rs`.
- Edited: about 20 existing files in `ui/src/`, plus `cli/src/daily_driver/pill_config.rs` and
  `voice_rs/tests/guardrails.rs`. Not touched: `card_flow.rs`, `ui/Cargo.toml`, `Cargo.lock`, every
  protected path.
- The work is on its own line, `feat/thread-corner-column`, made in place. No second copy of the
  project, because the disk has 3.8 GB free.
- Nothing is built until you type `/contract open thread-corner-column`.
