# Contract: robot-vector-mascot

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
The pill becomes the robot from `ui/assets/robot.svg`, drawn natively as separate vector parts (antenna, head, face, eyes, mouth, body, arms, feet) instead of a picture, so any part's color can be changed in one place and parts can react to state. Left-click opens the card without dictation, and right-click still moves the robot.

## Domains
Domains: ui
Verify-Timeout: 900

## Acceptance criteria
- AC-001: The robot on screen is drawn from the vector data in `ui/assets/robot.svg` at runtime, and no robot picture (`.png` or `.rgba`) ships in the app.
  - evidence: ui/tests/robot_vector/main.rs "the robot is drawn from the svg and no robot picture ships"
  - breaker: the pill still loads `robot@2x.rgba` or any baked robot bitmap.
- AC-002: The native drawing of the whole robot at 2x matches a WebKit render of the same SVG: alpha-silhouette overlap of at least 0.98, and a mean color difference of at most 4 out of 255 per channel.
  - evidence: ui/tests/robot_vector/fidelity.rs "the native robot matches the webkit reference render"
  - breaker: gradients, masks, the clip path or `use` copies are dropped, or the drawing is flipped upside down.
- AC-003: Each of the 20 named parts in the SVG (panel-left through antenna-cap) is its own layer, stacked in SVG paint order at its SVG position.
  - evidence: ui/tests/robot_vector/parts.rs "every named svg part is its own layer in paint order"
  - breaker: parts are merged into one layer, one is missing, or the body is stacked over the arms.
- AC-004: Setting one robot color in code (keyed by the SVG color name, such as `antenna-cap`) changes only the pixels of the parts that use that color; every other part is unchanged.
  - evidence: ui/tests/robot_vector/parts.rs "a code color override recolors only the parts that use it"
  - breaker: colors are baked in, or one override bleeds into other parts.
- AC-005: With no code override, each part uses the color named at the top of `robot.svg`, so editing the SVG alone changes the robot.
  - evidence: ui/tests/robot_vector/parts.rs "with no override the svg color names set the colors"
  - breaker: colors are copied into code and the SVG's color list is ignored.
- AC-006: An unknown element or attribute is skipped with one log line, and a broken SVG (bad path data, missing part, bad number) never crashes the app: the pill falls back to a plain drawn rounded shape and logs why.
  - evidence: ui/tests/robot_vector/fidelity.rs "a broken svg falls back to a plain shape without crashing"
  - breaker: a malformed path panics or leaves the pill blank.
- AC-007: The robot is drawn sharp at 1x, 2x and 3x screen scale (drawn at that scale, not stretched from a fixed bitmap), with the silhouette matching across scales.
  - evidence: ui/tests/robot_vector/fidelity.rs "the robot is drawn sharp at every screen scale"
  - breaker: one fixed-size bitmap is stretched, so 3x is blurry or 1x is mis-sized.
- AC-008: The antenna cap glows steadily while listening and pulses while thinking or speaking; it returns to its normal color when idle.
  - evidence: ui/tests/robot_vector/parts.rs "the antenna cap shows listening thinking and speaking"
  - breaker: a state is ignored, or the pulse is left running after the turn ends.
- AC-009: Left-click on the robot opens or closes the 600 x 560 card and never starts dictation; right-click still toggles move mode, and move mode still shows its glow.
  - evidence: ui/tests/robot_vector/main.rs "left click opens the card and right click still moves the robot"
  - breaker: a click sends `ptt_start`, or move mode no longer toggles or glows.
- AC-010: Parsing and drawing every part once at start takes at most 30 ms (release build), and nothing is redrawn while the robot is idle.
  - evidence: ui/tests/robot_vector/fidelity.rs "parsing and drawing the robot fits the start time budget"
  - breaker: the SVG is reparsed or parts are redrawn every frame.
- AC-011: The layout rules hold: no code file over 350 lines, at most 8 code files per folder, no new crate in `Cargo.lock`, and no banned words.
  - evidence: ui/tests/robot_vector/main.rs "layout lock file and repo rules hold for the robot work"
  - breaker: a renderer file grows past 350 lines, or a new crate is pulled in for SVG parsing.

## Checklist coverage
- UI-1 -> criterion:AC-006
- UI-2 -> out-of-scope: the robot is a mouse target only; the card stays reachable by the existing push-to-talk hotkey, and move mode already has arrow keys (AC-009 keeps them).
- UI-3 -> out-of-scope: the robot has no text, and the 600 x 560 card is not changed by this contract.

## Edge cases
- A malformed path, an unknown element or a missing named part in `robot.svg` -> AC-006
- A Retina screen, a plain 1x screen, or the robot dragged between them -> AC-007
- A code color override for a name the SVG does not use -> AC-004
- A state change arriving while move mode is on -> AC-009
- Dark or light desktop behind the robot -> out-of-scope: the robot keeps its own colors on any background.

## Out of scope
- Moving limbs, walking or other body animation beyond the antenna cap.
- A settings screen for picking robot colors.
- Full SVG support: filters, text, strokes, and transforms other than translate are not drawn.

## Decisions
- D1 source of truth: `ui/assets/robot.svg` stays the one file for shape and default colors, embedded with `include_str!` and parsed at start | one file to edit, no build step | REVERSIBLE
- D2 renderer: a small in-house SVG-subset renderer on Core Graphics (paths M L H V C Q Z, rect, ellipse, use, translate, opacity, fill-rule, linear and radial gradients in bounding-box units, mask, clip path), with one layer per named part drawn at the screen's scale | no new crates, keeps the full shading, and each part can be recolored or animated | REVERSIBLE
- D3 recolor: a robot color table in `ui/src/native/palette.rs`, keyed by the SVG color names; a value set there wins over the SVG default | one place in code for colors | REVERSIBLE
- D4 pictures: `robot@2x.png` and `robot@2x.rgba` are removed from `ui/assets`; a WebKit render of the SVG is kept only as the test reference `ui/tests/robot_vector/reference@2x.png` | gives AC-002 a ground truth without shipping a picture | REVERSIBLE
- D5 state hint: the antenna cap glow and pulse replace the small gray dot from the picture version | uses the real part instead of an extra mark | REVERSIBLE
- D6 folders: renderer code in `ui/src/native/robot_art/` (passes the plan gate's folder rule through "robot"), tests in `ui/tests/robot_vector/` | `ui/src/native` already holds 8 files | REVERSIBLE
- D7 behavior kept from the picture version: the 74 x 97 pt slot, left-click opens the card with no dictation, right-click move mode | already built and passing 56 of 56 pill tests | REVERSIBLE
- D8 branch: make `feat/robot-vector-mascot` from `main`, carrying the uncommitted 600 x 560 card and composer work, so both ship together | that work is not saved anywhere yet | REVERSIBLE
- D9 builds: free `target/debug` (1.7 GB) first, then build in `target/robot` with 2 jobs and delete it after; no on-screen UI suites; the live app is rebuilt only at merge | free disk is about 4.6 GB | REVERSIBLE
