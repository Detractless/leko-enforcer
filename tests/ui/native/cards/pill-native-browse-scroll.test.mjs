// The scroll bar of the Browse models page on the real bar: a list of more than five models shows a thin bar at the
// right edge, a wheel turn moves the list and the bar follows, and a list of five or fewer shows no bar.
// Facts come from the debug pill's snapshot key `browse_scroll`: offset (how far the list is scrolled, in points), max
// (the most it can scroll) and bar (null, or the real layer: hidden, x, y, w, h). The thread's own scroll is `scroll`.
// Hooks: browse_fill (n made-up models, no network), page_wheel (dy, like one wheel turn: a negative dy scrolls down).
// Written with the build; not run in the queue, only once at the end with the user's yes.
// Start it with LEKO_PILL_BIN=target/ladder/debug/leko-pill node --test tests/ui/native/cards/pill-native-browse-scroll.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { click, corner, debug, openMenu, place, reply, sleep, snapshot, withDebugPill } from '../pill-probe.mjs';

const QUERY = 'What is on my list today?';
const SHORT = 'Two things today.';
const entry = (id, group, state) => ({ id, name: id[0].toUpperCase() + id.slice(1), group, state });
const MIXED = [entry('instant', 'device', 'ready'), entry('claude', 'tool', 'ready'), entry('gemini', 'tool', 'connect'), entry('codex', 'tool', 'ready')];
const key = (pill, code) => debug(pill, { debug: 'footer_key', code });
const ROW_H = 46;
const ROOM_H = 230;

/** On the Add model page: Hugging Face (down three rows, Return) opens Browse. Returns the snapshot once the page is open. */
async function enterBrowse(pill) {
  for (let i = 0; i < 3; i += 1) await key(pill, 125);
  await key(pill, 36);
  let shot = await snapshot(pill);
  for (let i = 0; i < 40 && !(shot.menu.title === 'Browse models' && shot.browse_box.open); i += 1) { await sleep(100); shot = await snapshot(pill); }
  return shot;
}

/** From the resting bar: Settings, Models, Add model, then Browse. */
async function openBrowse(pill) {
  const rest = await reply(pill, SHORT, QUERY);
  const settings = await openMenu(pill, corner(rest).barPt);
  await click(pill, corner(settings, 'settings').rowPt(2));
  await sleep(400);
  const models = await snapshot(pill);
  await click(pill, corner(models, { models: 4 }).rowPt(4));
  await sleep(400);
  return enterBrowse(pill);
}

/** Puts `n` made-up models on the page and reads what the window shows after the redraw. */
async function fill(pill, n) {
  await debug(pill, { debug: 'browse_fill', n });
  await sleep(300);
  return (await snapshot(pill)).browse_scroll;
}

/** One wheel turn by `dy` (negative scrolls down); returns what the pill took and the facts after the redraw. */
async function wheel(pill, dy) {
  const { took } = await debug(pill, { debug: 'page_wheel', dy });
  await sleep(300);
  const shot = await snapshot(pill);
  return { took, scroll: shot.browse_scroll, thread: shot.scroll };
}

test('the wheel moves the browse list and the bar follows', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const open = await openBrowse(pill);
    assert.equal(open.menu.title, 'Browse models', 'the Browse page is open');
    // Twelve models: more than five, so the bar shows, at the top of the list and the top of its track.
    const top = await fill(pill, 12);
    assert.equal(top.max, 12 * ROW_H - ROOM_H, 'the list can scroll by what the room cannot show');
    assert.equal(top.offset, 0, 'the list starts at its top');
    assert.ok(top.bar && top.bar.hidden === false, 'the bar shows for a list of twelve');
    assert.ok(top.bar.h > 0 && top.bar.h < ROOM_H, 'it is shorter than the room: it is the share of the list that shows');
    const thread = (await snapshot(pill)).scroll;
    // A wheel turn moves the list and the bar, and not the thread.
    const down = await wheel(pill, -100);
    assert.equal(down.took, true, 'the page takes the wheel');
    assert.equal(down.scroll.offset, 100, 'the list moved down');
    assert.ok(down.scroll.bar.hidden === false && down.scroll.bar.y > top.bar.y, 'the bar followed it down');
    assert.equal(down.scroll.bar.h, top.bar.h, 'its length stays the same');
    assert.equal(down.thread, thread, 'the thread behind the page did not move');
    // To the end: the list stops at its last row and the bar stops at the foot of its track.
    const end = await wheel(pill, -1.0e6);
    assert.equal(end.scroll.offset, top.max, 'the list stops at the end');
    assert.ok(end.scroll.bar.y > down.scroll.bar.y, 'the bar is lower still');
    const more = await wheel(pill, -50);
    assert.deepEqual([more.scroll.offset, more.scroll.bar.y], [end.scroll.offset, end.scroll.bar.y], 'a turn past the end moves nothing');
    // And back to the top.
    const up = await wheel(pill, 1.0e6);
    assert.equal(up.scroll.offset, 0, 'the list is back at its top');
    assert.equal(up.scroll.bar.y, top.bar.y, 'and so is the bar');
    // A longer list gives a shorter bar.
    const long = await fill(pill, 40);
    assert.ok(long.bar.hidden === false && long.bar.h < top.bar.h, 'forty models give a shorter bar than twelve');
    // Five models fit the room: no bar, nothing to scroll.
    const five = await fill(pill, 5);
    assert.deepEqual([five.bar.hidden, five.max, five.offset], [true, 0, 0], 'five models: no bar');
  }, { modelList: MIXED, hiddenModels: [] });
});
