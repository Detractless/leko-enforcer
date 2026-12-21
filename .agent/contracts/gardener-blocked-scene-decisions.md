# F6b gardener-blocked-scene: decisions

Contract draft: `gardener-blocked-scene.md` (10 criteria, Domains: ui). No code changed on main.
Reply "approve all" to take every recommended answer, or name the number you want changed.

## What the probe found
- **Today the gardener never turns.** `scenes.js:194` fixes `facing = -1`, and `translate(-28 0)` holds him in place. He faces the sprout at x -76 and the drops land on it. Only breathing, the can tilt, the drops and the sprout sway move.
- **Body, measured from the code:**
  - standing height H is about 65 units;
  - torso 0.39 H (too long), legs 0.44 H (too short), arms 0.37 H (a bit short), head 0.135 H (fine).
  - The Climber uses longer limbs: thigh 16.5, shin 16, arm 14 + 13.5. The gardener has 14.8, 14.8, 12.2 + 12.
- **The recall note's own text is not in the repo** or in memory. Only the F6a decision page mentions it ("turn-around and body fix never delivered"). Decision 1 below says what "turn-around" means, so please check it.
- **Page rules hold today:** no buttons, links, domain, rule name or branding. Captions have no dashes. Reduced motion draws one still frame. The frame loop keeps running in a hidden tab.
- **Colors:** grays, sage `#98af91`/`#526f50` and petal `#eed1bc`/`#a65450`. There are also warm sun tones (`#cfc5b0`, `#dcd3be`, `#bfb08e`, `#c7b690`) and a brown flower centre `#b0874d`.
- **Size:** `scenes.js` 240 lines, `blocked.html` 192, `blocked.css` 99. The ui folder has 4 code files.
- **Guards that must change on purpose:** 6 tests in 4 files.
  - `cli/tests/guardrails.rs`: `PROTECTED_DIGEST`, used by 2 tests. The F5 check (`F5_BASE`) and the F6 check (`F6_BASE`) refuse any change to src/blocker-extension.
  - `daemon/tests/guardrails.rs`, `voice_rs/tests/guardrails.rs` and `glide/tests/guardrails.rs` refuse protected changes against `main`. The glide check already has a 5-file allowlist; this is a one-line edit in glide tests, not in `glide/src/msi/`.
  - The JS caption tests in `tests/js/blocked-page-scenes.test.mjs` keep passing unchanged, because the captions and markup ids stay.
  - The 3 Python digest tests already fail on main (3 failures, 9 errors), so they are left out.

## Decisions (recommended answer first)
1. **Turn-around:** he turns in place from the weeds to the sprout, waters it, then turns back. He never walks. It acts out the caption and keeps the old "stationary gardener" rule.
2. **Loop timing:** 4 s looking at the weeds, a 1.2 s turn, 7.6 s watering and a 1.2 s turn back, about 14 s in all.
3. **Proportions:** legs 0.47 to 0.52 H, torso 0.28 to 0.34 H, head 0.12 to 0.15 H and arms 0.38 to 0.44 H. Feet stay on the ground, knees bend forward. Today's figure fails the leg and torso numbers, so the test proves the fix.
4. **Colors:** keep every current color, including the sun tones and the flower centre. A new test freezes the set, and the gardener stays ink-only.
5. **Hidden tab:** the shared frame loop stops while the tab is hidden and resumes with no jump. The Climber looks the same.
6. **Guards:** each of the 6 guards allows exactly `scenes.js`, `blocked.html` and `blocked.css`. The new digest gets a comment naming F6b. One new Rust guard test proves nothing else changed.
7. **Split rule:** if `scenes.js` would pass 350 lines, the Gardener moves to `ui/gardener-scene.js`.
8. **Going live:** merge, then reload the extension in each browser. No store upload. The pill and daemon are not restarted.
