// AC-006: the reply card reveals words on time, lays out tables, wraps, scrolls and closes.
import test from 'node:test';
import assert from 'node:assert/strict';
import { centroid, click, closeByMenu, debug, inside, mid, msg, outputLines, place, render, replay, sleep, snapshot, state, waitFor, withDebugPill } from '../pill-probe.mjs';

const words = (body) => body.trim().split(/\s+/).filter(Boolean).length;
const card = (text, extra = {}) => ({ type: 'reply_card', text, ...extra });

test('the reply card reveals, lays out tables and closes like the web card', () => {
  // Word timings drive the reveal while speaking: one word per timing.
  const timed = replay([
    msg(0, state('speaking')),
    msg(1000, card('one two three four', { word_timings_ms: [0, 100, 200, 300] })),
    { t: 1050, op: 'query' }, { t: 1150, op: 'query' }, { t: 1250, op: 'query' }, { t: 1350, op: 'query' },
  ]);
  assert.deepEqual(timed.slice(1).map((r) => words(r.card.body)), [1, 1, 2, 3, 4], 'one word per timing, on time');

  // Without timings, the duration spreads the words; the reveal ends by the duration.
  const spread = replay([
    msg(0, state('speaking')),
    msg(10, card('alpha beta gamma delta epsilon zeta eta theta', { duration_ms: 800 })),
    { t: 400, op: 'query' }, { t: 830, op: 'query' },
  ]);
  assert.ok(words(spread[2].card.body) > 1 && words(spread[2].card.body) < 8, `half way shows part: ${spread[2].card.body}`);
  assert.equal(words(spread[3].card.body), 8, 'all words by the end of the duration');

  // A Markdown table becomes aligned columns and rows; the text above it stays as the body.
  const table = replay([msg(0, card('Your week:\n\n| Day | Plan |\n| --- | --- |\n| Mon | Gym |\n| Tue | Rest |')), { t: 2000, op: 'query' }]);
  assert.deepEqual(table[1].card.columns, ['Day', 'Plan']);
  assert.deepEqual(table[1].card.rows, [['Mon', 'Gym'], ['Tue', 'Rest']]);
  assert.match(table[1].card.body, /Your week:/);
  assert.doesNotMatch(table[1].card.body, /\|/, 'no raw table pipes in the body');

  // An empty reply opens no card.
  const empty = replay([msg(0, card('')), msg(10, card('   \n  '))]);
  assert.equal(empty[0].card.active, false);
  assert.equal(empty[1].card.active, false);

  // The X closes the card and stops speech; Escape closes it at once. An outside click does not.
  const closeX = replay([msg(0, state('speaking')), msg(10, card('Speaking now.')), { t: 100, op: 'close' }]);
  assert.equal(closeX[2].card.active, false);
  assert.deepEqual(closeX[2].posts.filter((a) => a === 'stop' || a === 'thread_end'), ['stop', 'thread_end'], `X posts ${closeX[2].posts}`);
  const escape = replay([msg(0, card('Done talking.')), { t: 1000, op: 'key', key: 'cancel' }]);
  assert.equal(escape[1].card.active, false, 'Escape closes the card');
  const outside = replay([msg(0, state('speaking')), msg(10, card('Still talking.')), { t: 100, op: 'outside' }]);
  assert.equal(outside[2].card.active, true, 'an outside click leaves the card open');
  assert.deepEqual(outside[2].posts.filter((a) => a === 'stop' || a === 'thread_end'), [], 'and sends nothing to the voice');

  // No idle close: an unused card stays open, with or without speech or a pointer on it.
  const silent = replay([msg(0, card('Short note.')), { t: 29_900, op: 'query' }, { t: 30_700, op: 'query' }, { t: 600_000, op: 'query' }]);
  assert.equal(silent[1].card.active, true, 'a silent card stays until 30 s');
  assert.equal(silent[2].card.active, true, 'and after 30 s');
  assert.deepEqual([silent[3].card.active, silent[3].next_wake], [true, null], 'and ten minutes on, with no timer left running');
  assert.deepEqual(silent.flatMap((s) => s.posts).filter((a) => a === 'stop' || a === 'thread_end'), [], 'nothing ends the thread');
  const spoken = replay([
    msg(0, state('speaking')), msg(10, card('Spoken reply.')), msg(500, state('idle')),
    { t: 20_000, op: 'query' }, { t: 30_400, op: 'query' }, { t: 30_700, op: 'query' },
  ]);
  assert.equal(spoken[3].card.active, true, 'a spoken card is still there long after speech');
  assert.equal(spoken[4].card.active, true, 'and 29.9 s after the speech ended');
  assert.equal(spoken[5].card.active, true, 'and it stays past 30 s after the reply ended');
  const hovered = replay([
    msg(0, state('speaking')), msg(10, card('Hover me.')), { t: 100, op: 'card_hover', on: true }, msg(500, state('idle')),
    { t: 70_000, op: 'query' }, { t: 70_010, op: 'card_hover', on: false }, { t: 99_900, op: 'query' }, { t: 100_300, op: 'query' },
  ]);
  assert.equal(hovered[4].card.active, true, 'hover keeps the card open');
  assert.equal(hovered[6].card.active, true, 'just under 30 s after the hover ends');
  assert.equal(hovered[7].card.active, true, 'and past 30 s after it: the card stays');
  const quiet = replay([msg(0, card('Done.')), { t: 100, op: 'close' }, { t: 5000, op: 'query' }]);
  assert.equal(quiet[2].next_wake, null, 'a closed card leaves nothing to wake for');
});

test('long cards wrap to the card width and scroll inside the screen', () => {
  const long = Array.from({ length: 80 }, (_, i) => `Line ${i + 1} of a long reply.`).join('\n');
  const wide = 'word '.repeat(200).trim();
  const out = render([
    { t: 0, msgs: [card('Short.')] },
    { t: 3000 },
    { t: 3100, msgs: [card(wide)] },
    { t: 9000 },
    { t: 9100, msgs: [card(long)], max_h: 300 },
    { t: 15000, max_h: 300 },
    { t: 15100, max_h: 300, scroll: -100000 },
    { t: 15200, max_h: 1300 },
  ]);
  const short = out[1].layout;
  const wrapped = out[3];
  assert.equal(wrapped.render.width, out[1].render.width, 'long text keeps the card width');
  assert.ok(wrapped.layout.content_h > short.content_h * 3, 'a long line wraps onto many lines');
  const small = out[5].layout;
  assert.ok(small.card_h <= 300, `the card fits a small screen: ${small.card_h}`);
  assert.ok(small.content_h > small.card_h, 'the rest of the text is reachable by scrolling');
  assert.equal(out[6].layout.scroll, small.content_h - small.card_h + 6, 'scrolling reaches the last line');
  assert.ok(out[7].layout.card_h <= 640, `the column is never taller than 640 pt, however large the screen: ${out[7].layout.card_h}`);
  // The pill is gray too; the column itself paints only neutral grays.
  for (const r of out) assert.equal(r.render.column_non_gray, 0);
});

// Live pixel checks on the real window: what the user sees, not what the layout says.
const TABLE = 'Here is the plan.\n\n| Day | Plan |\n| --- | --- |\n| Mon | Gym |\n| Tue | Rest |';
const gray = (lo, hi) => (p) => p[3] > 250 && p[0] === p[1] && p[0] >= lo && p[0] <= hi;
const count = (s, r, keep) => centroid(s, r, keep).n;

async function openCard(pill, text, query) {
  pill.send(state('speaking'));
  pill.send(card(text, { query, duration_ms: 200 }));
  await sleep(1200);
  return snapshot(pill);
}

/** Rows (card-local points) drawn as long #44 table lines, merged into one value per line. */
function tableLines(s) {
  const c = s.card; const out = [];
  // Stop above the 76 pt message bar: its top and bottom edges are gray rules too.
  for (let y = c[1]; y < c[1] + c[3] - 76; y += 0.5) {
    if (count(s, [c[0], y, c[2], 0.5], gray(0x40, 0x48)) > 200 && !out.some((v) => y - c[1] - v <= 1.5)) out.push(y - c[1]);
  }
  return out;
}

/** The bar as drawn, `h` tall at the foot of column `c` without its unseen 12 pt sides. */
const barBox = (c, h) => [c[0] + 12, c[1] + c[3] - h, 348, h];
const sameBox = (a, b) => a.every((v, i) => Math.abs(v - b[i]) < 0.01);

const apart = (a, b) => a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0] || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1];

test('the thread is a clear column in the bottom right corner, read top to bottom with the message bar and its top strip at the bottom', async () => {
  await withDebugPill(async (pill) => {
    for (const where of ['bottom', 'top']) {
      const slot = await place(pill, where);
      const s = await openCard(pill, TABLE, 'What is my plan this week?');
      const [c, v] = [s.card, s.visible];
      assert.deepEqual(s.slot, slot, 'the pill stays where it was saved');
      assert.ok(inside(c, v), `column ${c} stays inside the screen ${v}`);
      // The bar opens on the pill: centred on it, lower edges level (or the shortest move to stay 16 pt inside the screen), growing upward.
      const pillMid = s.slot[0] + s.slot[2] / 2;
      assert.ok(Math.abs(c[0] + c[2] / 2 - pillMid) < 0.51, `the column is centred on the pill (${c[0] + c[2] / 2} vs ${pillMid})`);
      assert.equal(c[2], 372, 'a 372 pt column');
      const lower = Math.min(s.slot[1] + s.slot[3], v[1] + v[3] - 16);
      assert.ok(Math.abs(c[1] - Math.max(lower - c[3], v[1] + 16)) < 0.51, `${where}: the bar's lower edge is level with the pill's (or 16 pt off the screen bottom), pushed down to 16 pt under the screen top when it is too tall`);
      assert.ok(c[3] <= 640, `the column is at most 640 pt tall (${c[3]})`);
      // The shape that grows out of the pill ends as the bar that is drawn: not the taller unseen column the chat stands in.
      assert.ok(c[3] > 76 + 60, `a chat stands above the bar (${c[3]})`);
      assert.ok(sameBox(s.anchor.shape.model, barBox(c, 76)), `${where}: the grow ends as the 76 pt bar ${barBox(c, 76)}, got ${s.anchor.shape.model}`);
      for (const [x, y] of [[c[0] + 5, mid(c).y], [c[0] + c[2] - 5, mid(c).y], [c[0] + 30, c[1] + 12]]) {
        assert.equal(s.at(x, y)[3], 0, `no box is drawn behind the thread: ${x - c[0]}, ${y - c[1]} is clear`);
      }

      const user = centroid(s, c, gray(34, 38));
      const bot = centroid(s, c, gray(25, 28));
      assert.ok(user.n > 400 && bot.n > 400, `both bubbles drawn (${user.n}, ${bot.n})`);
      assert.ok(user.y < bot.y, `user bubble (${user.y}) sits above Maeve (${bot.y})`);
      assert.ok(user.x > bot.x, 'user bubble is on the right, Maeve on the left');

      const rows = tableLines(s);
      assert.equal(rows.length, 2, `a line under the header and between rows, none after the last (${rows})`);
      const band = (top) => [c[0] + 20, c[1] + top, c[2] - 40, 12];
      const header = band(rows[0] - 13);
      const firstRow = band(rows[0] + 1);
      assert.equal(count(s, header, gray(0xD0, 0xFF)), 0, 'the band above the first line holds no body ink');
      assert.ok(count(s, header, gray(0x80, 0x9C)) > 15, 'it holds the muted header text');
      assert.ok(count(s, firstRow, gray(0xD0, 0xFF)) > 15, 'the band below it holds row text');

      const inColumn = await debug(pill, { debug: 'mouse', kind: 'moved', x: c[0] + 5, y: mid(c).y });
      assert.equal(inColumn.through, false, 'the gaps of the column take the mouse too');

      // The bar has no X: the card is closed from the menu's Exit row, which sends thread_end (never app_exit).
      const exits = outputLines(pill).filter((l) => l.action === 'thread_end').length;
      const page = await closeByMenu(pill);
      // The shrink starts as the Settings page that was showing (183 pt), whatever stood above it.
      const shut = await snapshot(pill);
      assert.ok(sameBox(page.anchor.shape.model, barBox(page.card, 183)), `${where}: with Settings open the shape is the page ${barBox(page.card, 183)}, got ${page.anchor.shape.model}`);
      assert.ok(sameBox(shut.anchor.shape.model, barBox(page.card, 183)), `${where}: the shrink starts as the page ${barBox(page.card, 183)}, got ${shut.anchor.shape.model}`);
      assert.ok(shut.anchor.shape.live[3] <= 183.01 && shut.anchor.shape.live[2] <= 348.01, `${where}: the shrinking shape is never larger than the page: ${shut.anchor.shape.live}`);
      assert.ok(await waitFor(async () => (await snapshot(pill)).card === null, 1000), 'the Exit row closes the card');
      assert.equal(outputLines(pill).filter((l) => l.action === 'thread_end').length, exits + 1, 'and sends thread_end once');
      await sleep(1400);
    }
  });
});

/** Where anything at all is drawn in the window across column `c`: the first row's top and the last row's foot. */
function drawnSpan(s, c) {
  const rows = [];
  for (let y = s.win[1]; y < s.win[1] + s.win[3]; y += 0.5) if (count(s, [c[0], y, c[2], 0.5], (p) => p[3] > 0)) rows.push(y);
  return [rows[0], rows.at(-1) + 0.5];
}

test('the bar a click on the pill opens is the bar alone: 16 pt under the screen top or level with the pill, with no unseen room around it', async () => {
  await withDebugPill(async (pill) => {
    const near = (a, b) => Math.abs(a - b) <= 1;
    for (const where of ['top', 'bottom']) {
      // Raised 10 pt: the 36 pt pill at the usual bottom spot reaches into the bar's 16 pt screen margin, where the bar stops short of it.
      const slot = await place(pill, where, 10);
      await click(pill, mid(slot));
      assert.ok(await waitFor(async () => (await snapshot(pill)).card !== null, 1500), `${where}: a click on the pill opens the bar`);
      await sleep(700);
      const s = await snapshot(pill);
      const [c, v] = [s.card, s.visible];
      const lower = Math.min(slot[1] + slot[3], v[1] + v[3] - 16);
      const top = Math.max(lower - 76, v[1] + 16);
      // With no chat the column that is placed and takes clicks is the 76 pt bar itself, not a taller one with the bar at its foot.
      assert.ok(Math.abs(c[1] - top) < 0.51 && Math.abs(c[3] - 76) < 0.01, `${where}: the column is the 76 pt bar at ${top}, got ${c}`);
      assert.ok(sameBox(s.anchor.shape.model, barBox(c, 76)), `${where}: the grow ends as the bar ${barBox(c, 76)}, got ${s.anchor.shape.model}`);
      const [first, last] = drawnSpan(s, c);
      assert.ok(near(first, top) && near(last, top + 76), `${where}: the bar is drawn from ${top} to ${top + 76}, got ${first} to ${last}`);
      if (where === 'top') assert.ok(near(first - v[1], 16), `the drawn bar starts 16 pt under the screen top, not ${first - v[1]}`);
      else assert.ok(near(last, slot[1] + slot[3]), `the drawn bar's foot is level with the pill's (${last} vs ${slot[1] + slot[3]})`);

      const through = async (y) => (await debug(pill, { debug: 'mouse', kind: 'moved', x: mid(c).x, y })).through;
      assert.deepEqual([await through(top + 38), await through(top - 30), await through(top + 106)], [false, true, true], `${where}: the bar takes the mouse; 30 pt above it and 30 pt below it do not`);

      // Settings is one taller bar on the same spot: near the top it grows down from the same line, near the foot it grows up.
      const page = await closeByMenu(pill);
      const pageTop = Math.max(lower - 183, v[1] + 16);
      assert.ok(Math.abs(page.card[1] - pageTop) < 0.51 && Math.abs(page.card[3] - 183) < 0.51, `${where}: Settings is the 183 pt bar at ${pageTop}, got ${page.card}`);
      const [pageFirst, pageLast] = drawnSpan(page, page.card);
      assert.ok(near(pageFirst, pageTop) && near(pageLast, pageTop + 183), `${where}: Settings is drawn from ${pageTop} to ${pageTop + 183}, got ${pageFirst} to ${pageLast}`);
      assert.ok(sameBox(page.anchor.shape.model, barBox(page.card, 183)), `${where}: with Settings open the shape is the page ${barBox(page.card, 183)}, got ${page.anchor.shape.model}`);
      assert.ok(await waitFor(async () => (await snapshot(pill)).card === null, 1000), `${where}: the Exit row closes the bar`);
      await sleep(1400);
    }
  });
});

test('scrolling a long card moves the text the natural way', async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const long = Array.from({ length: 40 }, (_, i) => `Line ${i + 1} of a long answer that wraps.`).join('\n\n');
    const followed = await openCard(pill, long, 'Tell me everything?');
    assert.ok(followed.scroll > 0, 'the card follows a long reply down as it appears');
    await debug(pill, { debug: 'scroll', dy: 100000 });
    const s = await snapshot(pill);
    assert.equal(s.scroll, 0, 'a swipe down goes back to the top');
    assert.ok(s.content_h > s.card[3], 'the card is taller than its view');
    // How far the text moved up: the shift that best lines the lower part of the card up again.
    const shift = (a, b) => {
      let best = [Infinity, 0];
      for (let d = 0; d <= 20; d += 0.5) {
        let sad = 0;
        for (let y = a.card[1] + 80; y < a.card[1] + 140; y += 0.5) {
          for (let x = a.card[0] + 20; x < a.card[0] + a.card[2] - 60; x += 3) sad += Math.abs(a.at(x, y)[0] - b.at(x, y - d)[0]);
        }
        if (sad < best[0]) best = [sad, d];
      }
      return best[1];
    };
    await debug(pill, { debug: 'scroll', dy: -10 });
    const after = await snapshot(pill);
    assert.equal(after.scroll, 10, 'a 10 point swipe up scrolls 10 points down the text');
    const moved = shift(s, after);
    assert.ok(Math.abs(moved - 10) <= 1, `and the text moves up with the fingers (${moved} points)`);
    await debug(pill, { debug: 'scroll', dy: 10 });
    assert.equal((await snapshot(pill)).scroll, 0, 'a swipe down goes back to the top again');
  });
});
