# Robot vector mascot: decisions to sign off

Contract: [robot-vector-mascot.md](robot-vector-mascot.md) (11 criteria, draft, not opened).
Each line has one recommended answer. Approve all, or name the ones to change.

## What the probe found
- `robot.svg` is 662 lines: 30 paths, 13 rects, 5 ellipses, 36 `use` copies, 47 gradients (377 color stops), 3 masks, 1 clip path, 2 translate moves and 17 named colors. It has no filters, text or strokes.
- It has 20 named parts: panel-left, panel-right, arm-left, arm-right, body, foot-left, foot-right, emblem (with 3 sub-parts), head-shell, face-bezel, face-display, eye-left, eye-right, mouth, antenna-base, antenna-stem and antenna-cap.
- The app has no SVG library, and the lock file may not gain crates. So the parts need a small built-in renderer, about 5 new code files, which needs this contract.
- The picture version (uncommitted) already has the 74 x 97 pt slot, left-click opening the card, right-click move mode and 56 of 56 pill tests passing. Only the drawing changes.
- Free disk is about 4.6 GB; `target/debug` holds 1.7 GB.

## Decisions (recommended answer first)
- **D1. One source file:** `robot.svg` holds the shape and default colors. Editing it changes the robot.
- **D2. Renderer:** a small built-in renderer on Core Graphics draws each of the 20 parts on its own layer, at the screen's sharpness. No new libraries.
- **D3. Colors in code:** a robot color table in `palette.rs`, keyed by the SVG color names (such as `antenna-cap`). A value there wins over the SVG.
- **D4. No pictures ship:** the `.png` and `.rgba` files are removed. One WebKit render is kept only as a test reference.
- **D5. State hint:** the antenna cap glows while listening and pulses while thinking or speaking, replacing the gray dot.
- **D6. Folders:** `ui/src/native/robot_art/` for code and `ui/tests/robot_vector/` for tests.
- **D7. Click behavior:** kept from the picture version.
- **D8. Branch:** `feat/robot-vector-mascot`, carrying the unsaved 600 x 560 card work too.
- **D9. Disk:** free `target/debug` first, build in `target/robot`, and delete it after.

## Risks
- AC-002's match bar (0.98 overlap, at most 4/255 color difference) is a guess. WebKit and Core Graphics smooth edges a little differently, and the bar may need loosening after the first real measurement.
- About 5 renderer files; mask and gradient details are the hardest part.
