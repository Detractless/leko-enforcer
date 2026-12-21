# Contract: gardener-blocked-scene

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.

## Goal
On the blocked page, the Gardener stands still in one place and turns around from the weeds to the sprout. He waters it, and his body has believable proportions. The page keeps its calm gray, sage and petal look, its exact captions, and its rule of no buttons, no domain, no rule name and no branding.

## Domains
Domains: ui

## Acceptance criteria
- AC-001: In one calm loop of about 14 s, the gardener faces the weeds on the right, turns around in place to face the sprout, waters it for most of the loop, then turns back. His hips never move sideways.
  - evidence: tests/js/gardener-scene-motion.test.mjs "the gardener turns around in place and waters the sprout"
  - breaker: The gardener walks, never turns, waters while facing the weeds, or the drops land more than 8 units from the sprout stem.
- AC-002: The turn is smooth. It takes about 1.2 s and passes through a front-facing pose. The can stays in the front hand, upright, and is lowered while turning. No drawn point jumps more than 2 units between two 60 fps frames.
  - evidence: tests/js/gardener-scene-motion.test.mjs "the turn is smooth and the can stays in hand"
  - breaker: The figure flips mirror-image in one frame, the can jumps to the other hand or turns upside down, or water pours during the turn.
- AC-003: In every frame, the body keeps human proportions measured against standing height H (ground line to top of head):
  - legs 0.47 to 0.52 H, torso 0.28 to 0.34 H, head 0.12 to 0.15 H and arms 0.38 to 0.44 H;
  - both feet stay on the ground line within 0.6 units;
  - knees bend toward the facing side and elbows bend behind.
  - evidence: tests/js/gardener-scene-motion.test.mjs "the gardener body keeps human proportions in every frame"
  - breaker: The long torso and short legs measured today (torso 0.39 H, legs 0.44 H) come back, a foot floats or sinks, or a knee bends backward.
- AC-004: The whole gardener, can and drops stay inside the clear middle of the picture in every frame, away from the faded left and right edges, so nothing is cut off at any window size.
  - evidence: tests/js/gardener-scene-motion.test.mjs "the gardener stays inside the clear part of the picture"
  - breaker: The turn swings the can or an arm into the faded edge mask or outside the viewBox, so it is clipped on a narrow window.
- AC-005: With reduced motion turned on, the page draws one still frame (the gardener facing the sprout with the can tilted and no falling drops) and schedules no animation frames.
  - evidence: tests/js/gardener-scene-motion.test.mjs "reduced motion shows one still watering frame"
  - breaker: Reduced motion still animates, shows the gardener facing the weeds, or freezes him halfway through the turn.
- AC-006: While the tab is hidden, the page schedules no animation frames. When it is shown again, it resumes from the same pose with no jump.
  - evidence: tests/js/gardener-scene-motion.test.mjs "a hidden tab schedules no frames and resumes smoothly"
  - breaker: A hidden blocked tab keeps a frame loop running forever, or the gardener snaps to a new pose when the tab comes back.
- AC-007: The page still shows exactly one scene with the exact captions "Attention is water." / "Give it to what you want to grow." and "You can't see the whole climb." / "However, you can choose your next step.". It has zero buttons, links, inputs, domain, rule name or branding. The Climber scene looks and moves exactly as before.
  - evidence: tests/js/blocked-page-scenes.test.mjs "gardener scene keeps weeds untouched and exact caption"
  - evidence: tests/js/blocked-page-scenes.test.mjs "one scene per block with no buttons branding or duplicate pill"
  - evidence: tests/js/gardener-scene-motion.test.mjs "the climber and captions are unchanged"
  - breaker: A caption is reworded, a control or a domain appears, or the Climber loop, timings or markup change.
- AC-008: Every color in the page is from today's set: grays, sage leaf, petal, the soft sun tones and the flower centre. The gardener, can and drops use only the ink colors. No new hue appears.
  - evidence: tests/js/gardener-scene-motion.test.mjs "the page keeps its calm palette with no new colors"
  - breaker: A blue, red, amber, green or other new color is added, or the gardener is drawn in sage or petal.
- AC-009: Only `src/blocker-extension/ui/scenes.js`, `blocked.html` and `blocked.css` change under protected paths. Every guard that checks those paths is updated openly:
  - the protected digest constant gets a comment naming this contract;
  - the F5 and F6 base checks, and the daemon, voice and glide checks against `main`, allow exactly those 3 files;
  - `src/page-regions/`, `enforcers/` and `glide/src/msi/` stay unchanged.
  - evidence: cli/tests/guardrails.rs "gardener_scene_changes_only_the_three_scene_files"
  - breaker: The digest is changed silently, a whole folder is allowed instead of 3 files, or any other protected file changes.
- AC-010: Every touched or new code file is 350 lines or less. Every touched folder has 8 code files or fewer. No added line has an em or en dash.
  - evidence: cli/tests/guardrails.rs "gardener_scene_changes_only_the_three_scene_files"
  - breaker: The turn logic pushes `scenes.js` over 350 lines, or a long dash reaches the page or a comment.

## Checklist coverage
- UI-1 -> out-of-scope: the blocked page is a static local scene with no data to load. Its timeout path already exists and is unchanged.
- UI-2 -> out-of-scope: the page has no actions by design (zero buttons), so there is nothing to reach by keyboard.
- UI-3 -> criterion:AC-004

## Edge cases
- The tab is hidden halfway through the turn -> AC-006
- Reduced motion is on when the page loads -> AC-005
- A very narrow window (360 px) or a very wide one (2560 px) -> AC-004
- Reduced motion is switched on while the page is already open -> out-of-scope: the page reads it at load, as it does today.
- `localStorage` is blocked in a private window -> out-of-scope: the scene choice code is not changed by this contract.

## Out of scope
- Any change to the Climber scene, the captions, the scene choice or the block event.
- Walking or any sideways movement of the gardener.
- Uploading the extension to a store. The change goes live when the extension is reloaded.
- The Python digest tests (`tests/python/cli/test_blocked_page.py`, `test_addon_runner.py`, `test_native_cli_json.py`). They already fail on main (3 failures, 9 errors) because they read the removed Python voice files.

## Decisions
- The turn-around means turning in place from the weeds to the sprout, then back | it acts out "Attention is water" and keeps the stationary gardener rule of native-leko-blocked-page AC-003 | REVERSIBLE
- Loop: 4 s looking at the weeds, 1.2 s turn, 7.6 s watering, 1.2 s turn back | calm pace, most of the time spent on the sprout | REVERSIBLE
- Proportion targets are legs 0.47 to 0.52 H, torso 0.28 to 0.34 H, head 0.12 to 0.15 H and arms 0.38 to 0.44 H | close to the Climber's limb lengths, and today's figure fails the leg and torso targets | REVERSIBLE
- Keep every current color, including the soft sun tones and the brown flower centre | they are part of the shipped look; the test freezes the set so nothing new creeps in | REVERSIBLE
- If `scenes.js` would pass 350 lines, move the Gardener into `src/blocker-extension/ui/gardener-scene.js` | keeps the cap without touching the Climber; the ui folder then has 5 code files | REVERSIBLE
- The hidden-tab fix lives in the shared frame loop, so the Climber also stops scheduling frames while hidden | same idle saving, with no visible change to the Climber | REVERSIBLE
