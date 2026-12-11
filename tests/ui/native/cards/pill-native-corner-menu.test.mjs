// The card's corner: one twin capsule (dots and cross) and its three row menu.
import test from 'node:test';
import assert from 'node:assert/strict';
import { actionCount, actionsFrom, click, corner, debug, msg, render, replay, reply, sleep, snapshot, state, withDebugPill, place } from '../pill-probe.mjs';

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

test('the corner shows one twin capsule with a hairline divider and no header text', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    // Two turns, so a "Turn 2" style label would have a reason to show.
    await reply(pill, 'First answer is short.', 'First question?');
    const s = await reply(pill, 'Second answer is short too.', 'Second question?');
    assert.ok(s.card, 'the card is open');
    const { cap } = corner(s);
    const bg = s.at(cap.x - 8, cap.y + 12)[0];
    const found = box(s, [cap.x - 10, cap.y - 1.5, cap.w + 10.5, cap.h + 3], bg);
    assert.ok(Math.abs(found[0] - cap.x) <= 1.5 && Math.abs(found[1] - cap.y) <= 1.5, `capsule corner ${found.slice(0, 2)} is 6 pt from the top and right edges (${cap.x}, ${cap.y})`);
    assert.ok(Math.abs(found[2] - 53) <= 2 && Math.abs(found[3] - 24) <= 2, `capsule is 53 x 24 pt, found ${found[2]} x ${found[3]}`);
    // The hairline: one thin column between the halves that differs from both sides.
    const mid = cap.x + 26;
    const rows = [cap.y + 7, cap.y + 10, cap.y + 12, cap.y + 15, cap.y + 17];
        const columns = [];
    for (let x = cap.x + 20; x <= cap.x + 33; x += 0.5) if (rows.every((y) => Math.abs(s.at(x, y)[0] - bg) > 6)) columns.push(x);
    assert.ok(columns.length >= 1 && columns.at(-1) - columns[0] <= 1.5, `one hairline about 1 pt wide near the middle (${columns})`);
    assert.ok(Math.abs(columns[0] - mid) <= 2, `the hairline sits in the middle (${columns[0]} against ${mid})`);
    // Dots on the left, a cross on the right: ink in both halves, none in the old round button spot.
    assert.ok(differing(s, [cap.x + 3, cap.y + 3, 20, 18], s.at(cap.x + 4, cap.y + 12)[0]) > 4, 'the dots are drawn in the left half');
    assert.ok(differing(s, [cap.x + 30, cap.y + 3, 20, 18], s.at(cap.x + 31, cap.y + 4)[0]) > 4, 'the cross is drawn in the right half');
    const top = [cap.x + 29, cap.y + 3, 15, 0.5];
    assert.equal(differing(s, top, bg, 4), 0, 'the right half is flat above the cross: no round button edge');
    // No header text: the strip left of the capsule holds only card background.
    const strip = [s.card[0] + 20, s.card[1] + 3, cap.x - s.card[0] - 30, 26];
    assert.equal(differing(s, strip, bg, 6), 0, 'no header text or label in the strip beside the capsule');
    assert.equal(s.turns, 2, 'both turns are on the card');
  });
  // The same facts from the layer layout: the viewport starts under the strip.
  const [scene] = render([{ theme: 'dark', t: 1000, msgs: [{ type: 'reply_card', text: SHORT, query: QUERY }] }]);
  assert.deepEqual(scene.layout.layers.viewport.slice(0, 2), [0, 32], 'the scrolling area starts 32 pt down, 2 pt under the capsule');
});

test('each half lights up alone and shows the hand, in dark and in light', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const open = await reply(pill, SHORT, QUERY);
    const c = corner(open);
    const hoverAt = async (p) => {
      await debug(pill, { debug: 'mouse', kind: 'moved', ...p });
      await sleep(150);
      return snapshot(pill);
    };
    const away = await hoverAt({ x: open.card[0] + 20, y: open.card[1] + open.card[3] - 14 });
    assert.deepEqual([away.hand, away.menu.hot], [false, 'none'], 'the card body keeps the arrow');
    const left = await hoverAt(c.menuPt);
    const right = await hoverAt(c.closePt);
    const leftOnly = await hoverAt(c.menuPt);
    const halves = (s) => [[c.cap.x + 1, c.cap.y + 1, 25, 22], [c.cap.x + 27, c.cap.y + 1, 25, 22]];
    const lit = (a, b, half) => differing(b, halves()[half], 0, 0) && (() => {
      let n = 0;
      for (let y = halves()[half][1]; y < halves()[half][1] + 22; y += 0.5) for (let x = halves()[half][0]; x < halves()[half][0] + 25; x += 0.5) if (Math.abs(a.at(x, y)[0] - b.at(x, y)[0]) > 6) n += 1;
      return n;
    })();
    assert.deepEqual([leftOnly.hand, leftOnly.menu.hot], [true, 'menu'], 'the dots half shows the hand and lights');
    assert.deepEqual([right.hand, right.menu.hot], [true, 'close'], 'the cross half shows the hand and lights');
    assert.ok(lit(away, leftOnly, 0) > 30, 'the left half changes when the pointer is on it');
    assert.ok(lit(away, leftOnly, 1) < 4, 'and the right half does not');
    assert.ok(lit(away, right, 1) > 30, 'the right half changes when the pointer is on it');
    assert.ok(lit(away, right, 0) < 4, 'and the left half does not');
    assert.equal(left.menu.hot, 'menu');
    const body = await hoverAt({ x: open.card[0] + open.card[2] / 2, y: open.card[1] + open.card[3] - 10 });
    assert.deepEqual([body.hand, body.menu.hot], [false, 'none'], 'the hand goes away over the card body');
  });
  // Neutral grays only, in both themes, with each half and each menu row lit.
  const scenes = [];
  for (const theme of ['dark', 'light']) {
    for (const hot of ['none', 'menu', 'close', 'row0', 'row1', 'row2']) {
      scenes.push({ theme, t: 1000, msgs: [{ type: 'reply_card', text: SHORT, query: QUERY }], menu: true, hot });
    }
  }
  const out = render(scenes);
  out.forEach((o, i) => assert.equal(o.render.non_gray, 0, `${scenes[i].theme} with ${scenes[i].hot} lit paints only neutral grays (${o.render.non_gray} tinted pixels)`));
});

test('the menu opens inside the card with exactly three rows and the pill does not move', { timeout: 60_000 }, async () => {
  for (const where of ['bottom', 'top']) {
    await withDebugPill(async (pill) => {
      await place(pill, where);
      const closed = await reply(pill, SHORT, QUERY);
          const c = corner(closed);
      await click(pill, c.menuPt);
      await sleep(200);
      const s = await snapshot(pill);
      assert.equal(s.menu.open, true, `${where}: the dots open the menu`);
      assert.deepEqual(s.menu.rows.map((r) => r.label), ['Mute voice', 'Copy last reply', 'Move pill'], 'exactly three rows, in order');
      assert.ok(s.card[3] >= 120, `the card is at least 120 pt tall with the menu open (${s.card[3]})`);
      assert.ok(same(s.capsule, closed.capsule), `${where}: the pill capsule stays at ${closed.capsule}, now ${s.capsule}`);
      assert.deepEqual(s.anchor.capsule.live, closed.anchor.capsule.live, `${where}: the pill's drawn spot did not move`);
      const menuBg = s.at(c.rowRect(0)[0] + 2, c.rowRect(0)[1] + 2)[0];
      for (const i of [0, 1, 2]) {
        const r = c.rowRect(i);
        assert.ok(r[1] + r[3] <= s.card[1] + s.card[3] - 3, `row ${i} lies inside the card`);
        assert.ok(r[0] >= s.win[0] && r[0] + r[2] <= s.win[0] + s.win[2] && r[1] + r[3] <= s.win[1] + s.win[3], `row ${i} lies inside the window, where clicks are taken`);
        assert.ok(differing(s, r, menuBg, 40) > 12, `row ${i} has its label drawn in full`);
        const over = await debug(pill, { debug: 'mouse', kind: 'moved', ...c.rowPt(i) });
        assert.equal(over.through, false, `row ${i} takes the mouse instead of passing it through`);
      }
      await click(pill, c.menuPt);
      await sleep(200);
      const back = await snapshot(pill);
      assert.equal(back.menu.open, false, 'the dots close it again');
      assert.ok(back.card, 'and the card stays');
      assert.deepEqual(back.anchor.capsule.live, closed.anchor.capsule.live, `${where}: the pill still has not moved`);
    });
  }
});

test('outside click and Esc close only the menu and leave the thread alone', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    await reply(pill, 'First answer.', 'First question?');
    const base = await reply(pill, 'Second answer.', 'Second question?');
    const c = corner(base);
    const sent = actionCount(pill);
    const open = async () => { await click(pill, c.menuPt); await sleep(150); assert.equal((await snapshot(pill)).menu.open, true, 'the menu is open'); };
    const onlyMenuClosed = async (why) => {
      await sleep(150);
      const s = await snapshot(pill);
      assert.equal(s.menu.open, false, `${why}: the menu closes`);
      assert.ok(s.card, `${why}: the card stays`);
      assert.equal(s.turns, base.turns, `${why}: the thread keeps its ${base.turns} turns`);
      assert.deepEqual(actionsFrom(pill, sent), [], `${why}: nothing is sent to the voice`);
    };
    await open();
    await click(pill, base.card && { x: base.card[0] + 30, y: base.card[1] + base.card[3] - 12 });
    await onlyMenuClosed('a click on the card outside the menu');
    await open();
    const heard = await debug(pill, { debug: 'outside' });
    assert.equal(heard.heard, true, 'the outside watcher listens while the menu is open');
    await onlyMenuClosed('a click in another app');
    await open();
    await debug(pill, { debug: 'key', name: 'cancel' });
    await onlyMenuClosed('Esc');
    await open();
    pill.send({ type: 'reply_card', text: 'A new reply.', query: 'Third?' });
    await sleep(300);
    assert.equal((await snapshot(pill)).menu.open, false, 'a new reply closes the menu');
    await debug(pill, { debug: 'key', name: 'cancel' });
    await sleep(500);
    const closed = await snapshot(pill);
    assert.equal(closed.card, null, 'a second Esc closes the card');
    assert.ok(actionsFrom(pill, sent).includes('thread_end'), 'and ends the thread');
  });
});

test('mute voice silences the reply at once and the row flips to unmute', { timeout: 60_000 }, async () => {
  const out = replay([
    msg(0, state('speaking', { duration_ms: 9000 })),
    msg(10, { type: 'reply_card', text: 'one two three four five six seven eight nine ten', query: QUERY, duration_ms: 9000 }),
    { t: 2000, op: 'menu' }, { t: 2010, op: 'menu_row', row: 0 }, { t: 2100, op: 'query' }, { t: 2300, op: 'query' },
    { t: 2400, op: 'menu_row', row: 0 },
  ]);
  const [, partial, , clicked, soon, later, again] = out;
  const reopened = later;
  assert.ok(partial.card.speaking, 'she is speaking before the click');
  assert.deepEqual(clicked.posts, ['mute_on'], 'the click posts mute_on and nothing else');
  assert.equal(clicked.card.speaking, false, 'the voice is silent at the click');
  assert.equal(clicked.state, 'idle', 'the pill stops looking like it speaks');
  assert.equal(clicked.card.active, true, 'the card stays');
  assert.equal(clicked.thread.rows[0].label, 'Unmute voice', 'the row flips at once');
  assert.ok(soon.card.body.split(' ').length > partial.card.body.split(' ').length || soon.card.body.includes('ten'), 'the text keeps appearing');
  assert.equal(later.card.body.trim(), 'one two three four five six seven eight nine ten', 'and finishes within 290 ms of the click');
  assert.equal(reopened.thread.rows[0].label, 'Unmute voice');
  assert.deepEqual(again.posts, ['mute_off'], 'clicking again posts mute_off');
  assert.equal(again.thread.rows[0].label, 'Mute voice', 'and the label flips back');
  // The live pill: the click writes the action to the voice, the setting file decides at start.
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    pill.send(state('speaking', { duration_ms: 9000 }));
    pill.send({ type: 'reply_card', text: 'one two three four five six seven eight nine ten', query: QUERY, duration_ms: 9000 });
    await sleep(500);
    const s = await snapshot(pill);
    const c = corner(s);
    const sent = actionCount(pill);
    await click(pill, c.menuPt);
    await click(pill, c.rowPt(0));
    const after = await snapshot(pill);
    assert.deepEqual(actionsFrom(pill, sent), ['mute_on'], 'mute_on reaches the voice with the click');
    assert.ok(after.card && after.menu.rows[0].label === 'Unmute voice' && after.menu.muted, 'the card stays and the row reads Unmute voice');
    assert.notEqual(after.state, 'speaking', 'the pill is no longer speaking');
  }, { muteVoice: false });
  await withDebugPill(async (pill) => {
    pill.send(state('thinking', { query: QUERY }));
    await sleep(300);
    const s = await snapshot(pill);
    assert.equal(s.menu.muted, true, 'a saved muteVoice true is read at start');
    await click(pill, corner(s).menuPt);
    assert.equal((await snapshot(pill)).menu.rows[0].label, 'Unmute voice', 'so the first row already offers Unmute voice');
  }, { muteVoice: true });
});

test('copy last reply puts the whole newest reply on the clipboard', { timeout: 60_000 }, async () => {
  const full = 'The newest answer has many words so it is still appearing when copied.';
  const out = replay([
    msg(0, state('speaking', { duration_ms: 9000 })),
    msg(5, { type: 'reply_card', text: 'An older answer.', query: 'Old?', duration_ms: 200 }), msg(400, state('idle')),
    msg(500, state('thinking', { query: 'Newest?' })), msg(520, state('speaking', { duration_ms: 9000 })),
    msg(530, { type: 'reply_card', text: full, query: 'Newest?', duration_ms: 9000 }),
    { t: 1500, op: 'menu' }, { t: 1510, op: 'menu_row', row: 1 }, { t: 1600, op: 'query' }, { t: 2500, op: 'query' },
  ]);
  const [pressed, shown, still, after] = out.slice(-4);
  assert.ok(pressed.card.body.length < full.length, 'the reply is only partly shown when copied');
  assert.deepEqual(shown.posts, ['card_copy'], 'copy asks for the clipboard once');
  assert.equal(shown.thread.last_reply, full, 'the text to copy is the whole newest reply, not what is shown and not an older one');
  assert.equal(shown.thread.rows[1].label, 'Copied', 'the row reads Copied');
  assert.equal(after.thread.menu_open, false, 'the menu closes after 0.9 s');
  assert.equal(still.thread.menu_open, true, 'and not before');
  const none = replay([{ t: 0, op: 'msg', msg: state('thinking', { query: QUERY }) }, { t: 100, op: 'menu' }, { t: 110, op: 'menu_row', row: 1 }]);
  assert.equal(none[2].thread.rows[1].dim, true, 'with no reply the row is dimmed');
  assert.deepEqual(none[2].posts, [], 'and a click does nothing');
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    pill.send(state('thinking', { query: QUERY }));
    await sleep(300);
    const waiting = await snapshot(pill);
    await click(pill, corner(waiting).menuPt);
    await click(pill, corner(waiting).rowPt(1));
    assert.equal((await snapshot(pill)).clipboard, null, 'nothing is written to the clipboard when there is no reply');
    pill.send(state('speaking', { duration_ms: 20000 }));
    pill.send({ type: 'reply_card', text: full, query: QUERY, duration_ms: 20000 });
    await sleep(400);
    const s = await snapshot(pill);
    if (!s.menu.open) await click(pill, corner(s).menuPt);
    await click(pill, corner(s).rowPt(1));
    const copied = await snapshot(pill);
    assert.equal(copied.clipboard, full, 'the real clipboard holds the whole reply');
    assert.equal(copied.menu.rows[1].label, 'Copied', 'the row reads Copied');
    await sleep(1200);
    assert.equal((await snapshot(pill)).menu.open, false, 'the menu closes by itself');
  });
});

test('move pill closes the thread and starts move mode', { timeout: 60_000 }, async () => {
  const out = replay([
    msg(0, state('speaking', { duration_ms: 3000 })), msg(10, { type: 'reply_card', text: 'An answer.', query: QUERY, duration_ms: 3000 }),
    { t: 500, op: 'menu' }, { t: 510, op: 'menu_row', row: 2 },
  ]);
  const moved = out.at(-1);
  assert.equal(moved.move_mode, true, 'move mode starts while a card was open');
  assert.equal(moved.card.active, false, 'the card closes');
  assert.ok(moved.posts.includes('thread_end'), 'the conversation ends');
  assert.ok(moved.posts.includes('move_toggle'), 'and the same move toggle a right click makes is posted');
  assert.deepEqual(moved.thread.earlier, [], 'no old bubbles are left behind');
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const s = await reply(pill, SHORT, QUERY);
    const c = corner(s);
    const sent = actionCount(pill);
    await click(pill, c.menuPt);
    await click(pill, c.rowPt(2));
    await sleep(500);
    const after = await snapshot(pill);
    assert.equal(after.card, null, 'the card is gone');
    assert.equal(after.move, true, 'the pill is in move mode');
    assert.ok(actionsFrom(pill, sent).includes('thread_end'), 'thread_end reached the voice');
  });
});
