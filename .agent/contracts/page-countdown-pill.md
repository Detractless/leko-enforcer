# Contract: page-countdown-pill

Written before any code. After the user opens it, the contract is locked: criteria cannot be edited to match the code.
Every "<...>" part must be replaced with real text. `/contract open <feature>` refuses a contract that is not complete.

## Goal
On a site with a time limit, the countdown is a thin floating pill instead of a circle, and the user can drag it anywhere in the tab; it stays where they leave it on that site.

## Domains
Domains: ui, web

## Acceptance criteria
- AC-001: The pill is about 84 by 28 px, shows the time left as m:ss in 13 px text with a bar under it that empties, and the bar turns red under 1:00.
  - evidence: tests/js/countdown-pill.test.mjs "the pill shows minutes and seconds and its bar empties"
  - breaker: the bar width is not tied to seconds left, or the red color never turns on under one minute.
- AC-002: Dragging the pill moves it and it stays where it is dropped; clicks on the page outside the pill still reach the page.
  - evidence: tests/js/countdown-pill.test.mjs "dragging moves the pill and page clicks outside it pass through"
  - breaker: the pill's wrapper catches pointer events for the whole page, or the pill snaps back after the drop.
- AC-003: The spot is saved per site, so after a reload or a new tab on the same site the pill comes back where it was left.
  - evidence: tests/js/countdown-pill.test.mjs "the pill comes back to its saved spot on the same site"
  - breaker: the spot is kept only in memory, or saved under one key for every site.
- AC-004: The pill always stays fully inside the window: after a resize, or when a saved spot would be off screen, it is pulled back in.
  - evidence: tests/js/countdown-pill.test.mjs "the pill stays inside the window after a resize"
  - breaker: a spot saved in a big window puts the pill off screen in a small one.
- AC-005: The pill can be moved without a mouse: Tab focuses it, the arrow keys move it 10 px (50 px with Shift), and Home puts it back in the bottom-right corner.
  - evidence: tests/js/countdown-pill.test.mjs "arrow keys move the focused pill and Home resets it"
  - breaker: the pill cannot take focus, or keys move it without saving the new spot.
- AC-006: A missing, broken or unreadable saved spot puts the pill in the bottom-right corner and nothing else breaks.
  - evidence: tests/js/countdown-pill.test.mjs "a bad saved spot falls back to the corner"
  - breaker: a saved value that is not two numbers, or a storage error, throws and the pill never shows.
- AC-007: One drag saves the spot once, on drop; a drag never also counts as a click.
  - evidence: tests/js/countdown-pill.test.mjs "one drop saves once and is not a click"
  - breaker: the spot is saved on every pointer move, or a short drag fires a click on the pill.
- AC-008: When Leko does not answer within 2 seconds, or answers with something bad, the pill stays hidden and blocking still works.
  - evidence: tests/js/countdown-circle.test.mjs "no answer or a bad answer hides the circle"
  - breaker: the pill shows 0:00 or NaN:NaN when the daemon is down.

## Checklist coverage
- UI-1 -> criterion:AC-008
- UI-2 -> criterion:AC-005
- UI-3 -> criterion:AC-004
- WEB-1 -> criterion:AC-008
- WEB-2 -> criterion:AC-006
- WEB-3 -> criterion:AC-007

## Derived checklist
Not used: Domains is ui, web.

## Edge cases
- the user drops the pill half outside the window -> AC-004
- the window shrinks after the pill was placed near the right edge -> AC-004
- the saved spot is text, a negative number or missing -> AC-006
- storage is full or denied -> AC-006
- the page moves to a new address on the same site without a reload -> AC-003
- a video goes full screen -> out-of-scope: the browser shows only the video element in full screen, so the pill cannot show there.
- the user drags the pill over an iframe -> AC-002

## Out of scope
- Hiding or closing the pill by hand.
- Moving the pill between tabs live; a new spot applies the next time the page loads.
- Any change to the time-left count, the re-sync timing or the block at 0:00.

## Decisions
- Keep the file countdown/countdown-circle.js and its 6 test names; draw a pill in it and put dragging in a new countdown/pill-drag.js | the closed page-countdown-circle contract points at those test names | REVERSIBLE
- Save the spot per site (domain without www.) in chrome.storage.local | the user asked to leave it where they put it on the page | REVERSIBLE
- Store the spot as a fraction of the window width and height | it stays in the same place when the window size changes | REVERSIBLE
- Default spot is bottom-right, 16 px from the edges | same corner as the circle | REVERSIBLE
