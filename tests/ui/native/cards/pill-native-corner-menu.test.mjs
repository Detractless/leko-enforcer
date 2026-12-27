// The message bar's top strip: the model button, the hold that shades the bar and opens the menu, and the lists that open upward.
import test from 'node:test';
import assert from 'node:assert/strict';
import { actionCount, actionsFrom, click, corner, debug, msg, openMenu, render, replay, reply, sleep, snapshot, state, withDebugPill, place } from '../pill-probe.mjs';

const QUERY = 'What is on my list today?';
const SHORT = 'Two things today.';
const same = (a, b) => a.length === b.length && a.every((v, i) => Math.abs(v - b[i]) < 0.01);
/** How many pixels of rect `r` (global points) differ from `base` by more than `by` in red. */
function differing(s, r, base, by = 12) {
  let n = 0;
  for (let y = r[1]; y < r[1] + r[3]; y += 0.5) for (let x = r[0]; x < r[0] + r[2]; x += 0.5) if (Math.abs(s.at(x, y)[0] - base) > by) n += 1;
  return n;
}
/** The box (global points) of pixels that differ from `base` inside `r`. */
function box(s, r, base) {
  let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
  for (let y = r[1]; y < r[1] + r[3]; y += 0.5) {
    for (let x = r[0]; x < r[0] + r[2]; x += 0.5) {
      if (Math.abs(s.at(x, y)[0] - base) <= 8) continue;
      [x0, y0, x1, y1] = [Math.min(x0, x), Math.min(y0, y), Math.max(x1, x), Math.max(y1, y)];
    }
  }
  return [x0, y0, x1 - x0 + 0.5, y1 - y0 + 0.5];
}

test('the message bar has a 32 pt strip with the model button, no dots, no X and no capsule', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    // Two turns, so a "Turn 2" style label would have a reason to show.
    await reply(pill, 'First answer is short.', 'First question?');
    const rest = await reply(pill, 'Second answer is short too.', 'Second question?');
    assert.ok(rest.card, 'the card is open');
    const { cap } = corner(rest);
    // The strip is the top 32 pt of the message bar, on the bar's own solid backing; the column has no box.
    const s = await snapshot(pill);
    const bar = [cap.x, cap.y, cap.w, 76];
    assert.equal(s.at(cap.x - 6, cap.y + 16)[3], 0, 'nothing is drawn beside the bar: the column has no box');
    assert.equal(s.at(cap.x + 150, cap.y + 3)[3], 255, 'the strip sits on the bar solid backing');
    const bg = s.at(cap.x - 6, cap.y + 16)[0];
    const found = box(s, [cap.x - 4, cap.y - 4, cap.w + 8, 84], bg);
    assert.ok(Math.abs(found[0] - bar[0]) <= 1.5 && Math.abs(found[2] - 348) <= 2 && Math.abs(found[3] - 76) <= 2, `the closed bar is 348 x 76 pt at x 12 (${found})`);
    // The model button is on the left, the rest of the strip is empty, and the strip ends in a 1 pt divider.
    assert.ok(differing(s, [cap.x + 8, cap.y + 4, 80, 24], s.at(cap.x + 150, cap.y + 16)[0]) > 20, 'the model name is drawn on the left');
    assert.equal(differing(s, [cap.x + 348 - 80, cap.y + 4, 66, 24], s.at(cap.x + 150, cap.y + 16)[0]), 0, 'no dots and no X are drawn on the right');
    assert.ok(differing(s, [cap.x + 150, cap.y + 31, 40, 1], s.at(cap.x + 150, cap.y + 16)[0], 4) > 20, 'the strip ends in a divider');
    assert.equal(s.turns, 2, 'both turns are on the card');
  });
  // The same facts from the layer layout: the viewport starts under the 6 pt top margin, and the bar is 76 pt.
  const [scene] = render([{ theme: 'dark', t: 1000, footer: true, msgs: [{ type: 'reply_card', text: SHORT, query: QUERY }] }]);
  assert.deepEqual(scene.layout.layers.viewport.slice(0, 2), [0, 6], 'the scrolling area starts 6 pt down');
  assert.equal(scene.layout.bar.top, 32, 'the strip is 32 pt');
});

test('a hold on the bar shades it left to right and opens the menu, and letting go early opens nothing', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const rest = await reply(pill, SHORT, QUERY);
    const c = corner(rest);
    const look = () => debug(pill, { debug: 'snapshot' });
    const press = async (p) => { await debug(pill, { debug: 'mouse', kind: 'moved', ...p }); await debug(pill, { debug: 'mouse', kind: 'down', ...p }); };
    await debug(pill, { debug: 'mouse', kind: 'moved', ...c.barPt });
    const over = await snapshot(pill);
    assert.deepEqual([over.hand, over.menu.hot, over.menu.shade], [false, 'none', 0], 'the empty strip keeps the arrow, lights nothing and shows no shade');
    // A plain click: the button is up again before the shade shows, and nothing opens.
    await click(pill, c.barPt, 180);
    await sleep(900);
    assert.deepEqual([(await look()).menu.open, (await look()).menu.shade], [false, 0], 'a click opens nothing');
    // Let go half way: the shade was part of the way across, runs back and nothing opens.
    // `shaded` is where (pt from the bar's left edge) the row `dy` pt down the bar differs from the bar at rest.
    const base = await snapshot(pill);
    const shaded =(s, dy) => Array.from({ length: 688 }, (_, i) => 2 + i / 2).filter((x) => Math.abs(s.at(c.cap.x + x, c.cap.y + dy)[0] - base.at(c.cap.x + x, c.cap.y + dy)[0]) > 8);
    await press(c.barPt);
    await sleep(500);
    const half = await snapshot(pill);
    assert.ok(half.menu.shade > 0.2 && half.menu.shade < 0.9 && !half.menu.open, `part of the way across after 0.5 s (${half.menu.shade})`);
    const [top, low, edge] = [shaded(half, 36), shaded(half, 70), shaded(half, 36).at(-1) ?? 0];
    assert.ok(edge > 60 && edge < 330 && top[0] < 6 && top.length > (edge - 2) * 1.8, `the left of the bar is shaded up to ${edge} pt and the right of it is not (${top.length} shaded)`);
    assert.ok(Math.abs((low.at(-1) ?? 0) - edge) <= 3 && low[0] > 5, `the shade ends at the same place low in the bar and stays inside its corner (${low[0]} to ${low.at(-1)})`);
    assert.equal(half.at(c.cap.x - 6, c.cap.y + 36)[3], 0, 'nothing is drawn beside the bar while it is held');
    await debug(pill, { debug: 'mouse', kind: 'up', ...c.barPt });
    await sleep(900);
    const let_go = await look();
    assert.deepEqual([let_go.menu.open, let_go.menu.shade], [false, 0], 'let go early: nothing opens and the shade is gone');
    assert.equal(shaded(await snapshot(pill), 36).length, 0, 'and no shade is left on the bar');
    // A pointer that moves away ends the hold too.
    await press(c.barPt);
    await sleep(200);
    await debug(pill, { debug: 'mouse', kind: 'drag', x: c.barPt.x + 12, y: c.barPt.y });
    await sleep(900);
    assert.equal((await look()).menu.open, false, 'a drag ends the hold');
    await debug(pill, { debug: 'mouse', kind: 'up', ...c.barPt });
    // Held all the way, on the strip and on the typing line: the Settings page opens with its two rows; a click on its back arrow shuts it.
    for (const [name, p, shut] of [['the strip', c.barPt, 'backPt'], ['the typing line', { x: c.cap.x + 120, y: c.cap.y + 54 }, 'backPt']]) {
      await press(p);
      await sleep(1000);
      const held = await snapshot(pill);
      assert.deepEqual([held.menu.open, held.menu.shade, held.menu.rows.map((r) => r.label)], [true, 0, ['Voice', 'Time style', 'Models', 'Exit']], `a hold on ${name} opens the menu`);
      await debug(pill, { debug: 'mouse', kind: 'up', ...p });
      await sleep(100);
      assert.equal((await look()).menu.open, true, `${name}: letting go after the shade leaves the menu open`);
      assert.equal(held.card[3], rest.card[3] + 107, `${name}: the Settings page is one 183 pt bar, 107 pt taller than the closed one`);
      await click(pill, corner(held, 'settings')[shut]);
      await sleep(300);
      assert.equal((await snapshot(pill)).menu.open, false, `after a hold on ${name}, a press on ${shut} shuts the Settings page`);
    }
    // A hold on the model button or a row is a click, never the shade.
    await press(c.modelPt);
    await sleep(400);
    assert.equal((await look()).menu.shade, 0, 'the model button starts no shade');
    await debug(pill, { debug: 'mouse', kind: 'up', ...c.modelPt });
  });
  // The Settings page paints only the red Exit row in color, in both themes, with each row lit (page_scenes.rs proves the rest is gray).
  const scenes = ['dark', 'light'].flatMap((theme) => ['none', 'row0', 'row1', 'row2', 'row3'].map((hot) => ({ theme, t: 1000, msgs: [{ type: 'reply_card', text: SHORT, query: QUERY }], footer: true, menu: true, hot })));
  const out = render(scenes);
  out.forEach((o, i) => assert.ok(o.render.column_non_gray > 0 && o.render.column_non_gray < 1000, `${scenes[i].theme} with ${scenes[i].hot} lit: only the Exit word and icon are colored (${o.render.column_non_gray} tinted pixels)`));
});

test('a full hold opens the menu inside the card with its four rows and the pill does not move', { timeout: 60_000 }, async () => {
  for (const where of ['bottom', 'top']) {
    await withDebugPill(async (pill) => {
      await place(pill, where);
      const closed = await reply(pill, SHORT, QUERY);
      const s = await openMenu(pill, corner(closed).barPt);
      assert.equal(s.menu.open, true, `${where}: a full hold on the bar opens the menu`);
      assert.deepEqual(s.menu.rows.map((r) => r.label), ['Voice', 'Time style', 'Models', 'Exit'], 'exactly four rows');
      assert.ok(s.card[3] >= 120, `the card is at least 120 pt tall with the menu open (${s.card[3]})`);
      assert.ok(same(s.capsule, closed.capsule), `${where}: the pill capsule stays at ${closed.capsule}, now ${s.capsule}`);
      assert.equal(s.anchor.capsule, null, `${where}: the pill is not drawn while the bar is open`);
      const o = corner(s, 'settings');
      const menuBg = s.at(o.rowRect(0)[0] + 2, o.rowRect(0)[1] + 2)[0];
      for (const i of [0, 1, 2, 3]) {
        const r = o.rowRect(i);
        assert.ok(r[1] + r[3] <= s.card[1] + s.card[3] - 3, `row ${i} lies inside the card`);
        assert.ok(r[0] >= s.win[0] && r[0] + r[2] <= s.win[0] + s.win[2] && r[1] + r[3] <= s.win[1] + s.win[3], `row ${i} lies inside the window, where clicks are taken`);
        assert.ok(differing(s, r, menuBg, 40) > 12, `row ${i} has its label drawn in full`);
        const over = await debug(pill, { debug: 'mouse', kind: 'moved', ...o.rowPt(i) });
        assert.equal(over.through, false, `row ${i} takes the mouse instead of passing it through`);
      }
      // Where the model button was there is now the back arrow: a click there shuts the page and opens no model list.
      await click(pill, o.backPt, 40);
      await sleep(300);
      const title = await snapshot(pill);
      assert.deepEqual([title.menu.open, title.menu.top_h], [false, 32], 'a click on the arrow shuts the Settings page and opens no model list');
      await click(pill, corner(await openMenu(pill, corner(title).barPt), 'settings').backPt);
      const back = (await sleep(300), await snapshot(pill));
      assert.ok(!back.menu.open && back.menu.top_h === 32 && back.card, 'the arrow shuts it again and the card stays');
      assert.deepEqual([back.anchor.capsule, same(back.slot, closed.slot)], [null, true], `${where}: the pill is still not drawn and its spot has not moved`);
    });
  }
});

test('a list opens and folds softly in steps, lands on its full height and the pill does not move', { timeout: 90_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const rest = await reply(pill, SHORT, QUERY);
    const centre = (r) => [r[0] + r[2] / 2, r[1] + r[3] / 2];
    const spot = (s) => JSON.stringify([s.slot, centre(s.capsule), s.anchor.capsule]);
    const home = spot(rest);
    /** Raw looks for 450 ms, without waiting for the list to stop: the bar as it is drawn each time. */
    const watch = async () => {
      const seen = [];
      const started = Date.now();
      while (Date.now() - started < 450) { seen.push(await debug(pill, { debug: 'snapshot' })); await sleep(5); }
      return seen;
    };
    for (const [name, rows, full] of [['modelPt', 3, 137], ['barPt', 'settings', 139]]) {
      assert.equal(rest.menu.top_h, 32, 'the bar starts folded');
      // The model list opens with a click; the menu opens 800 ms into a hold on the strip, so the looks start just before that.
      await debug(pill, { debug: 'mouse', kind: 'moved', ...corner(rest)[name] });
      if (name === 'barPt') { await debug(pill, { debug: 'mouse', kind: 'down', ...corner(rest)[name] }); await sleep(740); } else await click(pill, corner(rest)[name]);
      const up = await watch();
      const rising = up.map((s) => s.menu.top_h);
      assert.ok(rising.every((h, i) => i === 0 || h >= rising[i - 1]), `${name}: the bar only grows while it opens: ${rising}`);
      assert.ok(rising.some((h) => h > 32 && h < full), `${name}: it was seen part of the way open, so it did not snap: ${rising}`);
      assert.deepEqual([rising.at(-1), up.at(-1).menu.moving], [full, false], `${name}: it lands on ${full} and stops`);
      for (const s of up) assert.equal(spot(s), home, `${name}: the pill stayed put with the bar at ${s.menu.top_h}`);
      const open = await snapshot(pill);
      assert.equal(open.card[3], rest.card[3] + full - 32, `${name}: the card is taller by exactly the list`);
      // A click on the model button folds its list; the settings look folds with Esc.
      if (name === 'barPt') { await debug(pill, { debug: 'mouse', kind: 'up', ...corner(rest)[name] }); await debug(pill, { debug: 'key', name: 'cancel' }); } else await click(pill, corner(open, rows)[name]);
      const down = await watch();
      const falling = down.map((s) => s.menu.top_h);
      assert.ok(falling.every((h, i) => i === 0 || h <= falling[i - 1]), `${name}: the bar only shrinks while it folds: ${falling}`);
      assert.ok(falling.some((h) => h > 32 && h < full), `${name}: it was seen part of the way folded: ${falling}`);
      assert.deepEqual([falling.at(-1), down.at(-1).menu.moving], [32, false], `${name}: it lands folded and stops`);
      for (const s of down) assert.equal(spot(s), home, `${name}: the pill stayed put while it folded`);
      console.log(`# ${name}: seen opening at ${[...new Set(rising)]}, folding at ${[...new Set(falling)]}`);
    }
    // With nobody looking, the pill redraws the move often enough to look smooth.
    await click(pill, corner(rest).modelPt);
    await sleep(500);
    const calm = await debug(pill, { debug: 'snapshot' });
    assert.ok(calm.menu.steps >= 6, `the opening was drawn in ${calm.menu.steps} steps, at least 6`);
    console.log(`# steps in one 200 ms opening: ${calm.menu.steps}`);
  });
});

test('a moving list takes one even step per screen picture, a moving pointer adds none, and the window is resized once', { timeout: 60_000 }, async (t) => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const rest = await reply(pill, SHORT, QUERY);
    /** One click with a hand that keeps moving. Rows: [time stepped to, 1 if from the screen tick, bar height, window height, steps]. */
    const move = async (pt) => {
      await debug(pill, { debug: 'mouse', kind: 'moved', ...pt });
      await sleep(120);
      await debug(pill, { debug: 'frames' });
      await debug(pill, { debug: 'mouse', kind: 'down', ...pt });
      for (let i = 0; i < 20; i += 1) { pill.send({ debug: 'mouse', kind: 'moved', x: pt.x + (i % 2), y: pt.y }); await sleep(9); }
      await sleep(300);
      await debug(pill, { debug: 'mouse', kind: 'up', ...pt });
      return debug(pill, { debug: 'frames' });
    };
    const check = (name, got, full, winBefore, winAfter) => {
      const rows = got.frames;
      const ticks = rows.filter((r) => r[1] === 1);
      assert.deepEqual([rows.at(-1)[2], got.tick_on], [full, false], `${name}: it lands on ${full} and the screen tick is off again`);
      const heights = rows.map((r) => r[3]);
      assert.ok(heights.slice(0, -1).every((h) => h === winBefore) && heights.at(-1) === winAfter, `${name}: the window keeps one size for the whole move: ${[...new Set(heights)]}`);
      if (ticks.length === 0) return false;
      const gaps = ticks.slice(1).map((r, i) => r[0] - ticks[i][0]);
      const frame = [...gaps].sort((a, b) => a - b)[Math.floor(gaps.length / 2)];
      const late = gaps.filter((g) => Math.abs(g - frame) > 1.5);
      assert.ok(ticks.length >= 8 && frame >= 4 && frame <= 17.5, `${name}: ${ticks.length} pictures, ${frame.toFixed(1)} ms apart`);
      assert.ok(late.length <= 1, `${name}: the steps are evenly ${frame.toFixed(1)} ms apart, but ${late.length} were not: ${gaps.map((g) => g.toFixed(1))}`);
      assert.ok(ticks.every((r, i) => i === 0 || r[4] === ticks[i - 1][4] + 1), `${name}: every screen picture is exactly one step`);
      const first = rows.indexOf(ticks[0]);
      const between = rows.filter((r, i) => i > first && r[1] === 0);
      assert.ok(between.length >= 5, `${name}: the pointer moved ${between.length} times during the move`);
      assert.ok(rows.every((r, i) => i <= first || r[1] === 1 || (r[4] === rows[i - 1][4] && r[2] === rows[i - 1][2])), `${name}: a pointer move steps nothing`);
      console.log(`# ${name}: ${ticks.length} pictures ${frame.toFixed(2)} ms apart (${Math.min(...gaps).toFixed(2)} to ${Math.max(...gaps).toFixed(2)}), ${between.length} pointer moves in between`);
      return true;
    };
    const up = await move(corner(rest).modelPt);
    const open = await snapshot(pill);
    const down = await move(corner(open, 3).modelPt);
    const shut = await snapshot(pill);
    assert.deepEqual([open.menu.top_h, shut.menu.top_h, shut.win[3]], [137, 32, rest.win[3]]);
    const ticked = [check('opening', up, 137, open.win[3], open.win[3]), check('folding', down, 32, open.win[3], rest.win[3])];
    if (!ticked.every(Boolean)) t.skip('the screen gave no ticks (locked or asleep), so the timer moved the list');
  });
});

test('outside click and Esc close only the menu and leave the thread alone', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    await reply(pill, 'First answer.', 'First question?');
    const base = await reply(pill, 'Second answer.', 'Second question?');
    const c = corner(base);
    const sent = actionCount(pill);
    const open = async () => { assert.equal((await openMenu(pill, c.barPt)).menu.open, true, 'the menu is open'); };
    const onlyMenuClosed = async (why) => {
      await sleep(150);
      const s = await snapshot(pill);
      assert.equal(s.menu.open, false, `${why}: the menu closes`);
      assert.ok(s.card, `${why}: the card stays`);
      assert.equal(s.turns, base.turns, `${why}: the thread keeps its ${base.turns} turns`);
      assert.deepEqual(actionsFrom(pill, sent), [], `${why}: nothing is sent to the voice`);
    };
    await open();
    await click(pill, base.card && { x: base.card[0] + 30, y: base.card[1] + 20 }); // thread body, above the bar
    await onlyMenuClosed('a click on the card outside the menu');
    await click(pill, c.modelPt); await sleep(400); // Only the small model list is watched; Settings stays open on a click elsewhere.
    const heard = await debug(pill, { debug: 'outside' });
    assert.equal(heard.heard, true, 'the outside watcher listens while the small model list is open');
    await onlyMenuClosed('a click in another app');
    await open();
    await debug(pill, { debug: 'key', name: 'cancel' });
    await onlyMenuClosed('Esc');
    await open();
    pill.send({ type: 'reply_card', text: 'A new reply.', query: 'Third?' });
    await sleep(300);
    assert.equal((await snapshot(pill)).menu.open, true, 'a new reply leaves the open list as it is');
    await debug(pill, { debug: 'key', name: 'cancel' });
    await sleep(150);
    const folded = await snapshot(pill);
    assert.equal(folded.menu.open, false, 'Esc folds the list first');
    assert.ok(folded.card, 'and the card stays');
    await debug(pill, { debug: 'key', name: 'cancel' });
    await sleep(500);
    const closed = await snapshot(pill);
    assert.equal(closed.card, null, 'a second Esc closes the card');
    assert.ok(actionsFrom(pill, sent).includes('thread_end'), 'and ends the thread');
  });
});

test('mute voice silences the reply at once and the row keeps its name and flips its on or off state', { timeout: 60_000 }, async () => {
  const out = replay([
    msg(0, state('speaking', { duration_ms: 9000 })),
    msg(10, { type: 'reply_card', text: 'one two three four five six seven eight nine ten', query: QUERY, duration_ms: 9000 }),
    { t: 2000, op: 'menu' }, { t: 2010, op: 'menu_row', row: 0 }, { t: 2100, op: 'query' }, { t: 2300, op: 'query' },
    { t: 2400, op: 'menu_row', row: 0 },
  ]);
  const [, partial, , clicked, soon, later, again] = out;
  assert.ok(partial.card.speaking, 'she is speaking before the click');
  assert.deepEqual(clicked.posts, ['mute_on'], 'the click posts mute_on and nothing else');
  assert.equal(clicked.card.speaking, false, 'the voice is silent at the click');
  assert.equal(clicked.state, 'idle', 'the pill stops looking like it speaks');
  assert.equal(clicked.card.active, true, 'the card stays');
  assert.deepEqual([clicked.thread.rows[0].label, clicked.thread.muted, clicked.thread.list], ['Voice', true, 'Menu'], 'the state flips at once and the menu stays open');
  assert.ok(soon.card.body.split(' ').length > partial.card.body.split(' ').length || soon.card.body.includes('ten'), 'the text keeps appearing');
  assert.equal(later.card.body.trim(), 'one two three four five six seven eight nine ten', 'and finishes within 290 ms of the click');
  assert.equal(later.thread.muted, true);
  assert.deepEqual(again.posts, ['mute_off'], 'clicking again posts mute_off');
  assert.equal(again.thread.rows[0].label, 'Voice', 'and the label flips back');
  // The live pill: the click writes the action to the voice, the setting file decides at start.
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    pill.send(state('speaking', { duration_ms: 9000 }));
    pill.send({ type: 'reply_card', text: 'one two three four five six seven eight nine ten', query: QUERY, duration_ms: 9000 });
    await sleep(500);
    const s = await snapshot(pill);
    const c = corner(s);
    const sent = actionCount(pill);
    await click(pill, corner(await openMenu(pill, c.barPt), 'settings').rowPt(0));
    const after = await snapshot(pill);
    assert.deepEqual(actionsFrom(pill, sent), ['mute_on'], 'mute_on reaches the voice with the click');
    assert.ok(after.card && after.menu.rows[0].label === 'Voice' && after.menu.muted, 'the card stays and the row shows the on state');
    assert.notEqual(after.state, 'speaking', 'the pill is no longer speaking');
  }, { muteVoice: false });
  await withDebugPill(async (pill) => {
    pill.send(state('thinking', { query: QUERY }));
    await sleep(300);
    const s = await snapshot(pill);
    assert.equal(s.menu.muted, true, 'a saved muteVoice true is read at start');
    assert.equal((await openMenu(pill, corner(s).barPt)).menu.muted, true, 'so the first row already shows the on state');
  }, { muteVoice: true });
});

test('the Exit row shuts the bar to the pill, sends no app_exit, and a row past it does nothing', { timeout: 60_000 }, async () => {
  const start = [msg(0, state('speaking', { duration_ms: 3000 })), msg(10, { type: 'reply_card', text: 'An answer.', query: QUERY, duration_ms: 3000 }), { t: 500, op: 'menu' }];
  const past = replay([...start, { t: 510, op: 'menu_row', row: 4 }]).at(-1);
  assert.equal(past.card.active, true, 'a row past the four rows leaves the card open');
  assert.deepEqual(past.thread.rows.map((r) => r.label), ['Voice', 'Time style', 'Models', 'Exit'], 'the four rows');
  assert.ok(!past.posts.some((a) => a === 'app_exit' || a === 'thread_end' || a.startsWith('move_')), 'and it exits nothing and starts no move');
  const shut = replay([...start, { t: 510, op: 'menu_row', row: 3 }]).at(-1);
  assert.equal(shut.card.active, false, 'the Exit row closes the card');
  assert.deepEqual(shut.posts.filter((a) => a === 'app_exit' || a === 'thread_end'), ['thread_end'], 'it sends thread_end once and no app_exit');
  // The live pill: a full hold, then the Exit row.
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const rest = await reply(pill, SHORT, QUERY);
    const sent = actionCount(pill);
    await click(pill, corner(await openMenu(pill, corner(rest).barPt), 'settings').rowPt(3));
    await sleep(500);
    assert.equal((await debug(pill, { debug: 'snapshot' })).card, null, 'live: the card is gone');
    assert.deepEqual(actionsFrom(pill, sent), ['thread_end'], 'live: thread_end is sent and the app keeps running');
  });
});
