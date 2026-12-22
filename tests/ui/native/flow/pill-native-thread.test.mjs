// The column's thread: earlier bubbles stay, the view glides and fades, nothing slides under the message bar strip.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { corner, debug, msg, place, replay, reply, sleep, snapshot, state, withDebugPill } from '../pill-probe.mjs';

const words = (n, tag) => Array.from({ length: n }, (_, i) => `${tag}${i}`).join(' ');
// The column has no box: where no part is drawn the picture is clear and reads 0, so every
// solid bubble, table or row counts as ink against it.
const CLEAR = 0;
/** Mean distance from `bg` (0 to 1) over x samples in rows [y, y + h) of global points. */
function ink(s, x0, x1, y, h, bg) {
  let sum = 0; let all = 0;
  for (let yy = y; yy < y + h; yy += 0.5) for (let x = x0; x < x1; x += 2) { all += 1; sum += Math.abs(s.at(x, yy)[0] - bg) / 255; }
  return sum / all;
}
/** Moves the view to scroll position `to` (0 is the top) and returns the snapshot there. */
async function scrollTo(pill, to) {
  const now = await snapshot(pill);
  await debug(pill, { debug: 'scroll', dy: -(to - now.layers.scroll) });
  await sleep(120);
  return snapshot(pill);
}
/** Opens a long thread of `turns` turns that overflows the card. */
async function longThread(pill, turns = 2, size = 300) {
  let s;
  for (let i = 0; i < turns; i += 1) s = await reply(pill, words(size, `t${i}w`), `Question ${i}?`, { settle: 1200 });
  assert.ok(s.layers.content_h > s.layers.view_h + 100, `the thread overflows (${s.layers.content_h} against ${s.layers.view_h})`);
  return s;
}

test('a follow-up turn keeps the earlier bubbles and adds the new ones underneath', { timeout: 60_000 }, async () => {
  const table = 'Week:\n\n| Day | Plan |\n| --- | --- |\n| Mon | Gym |';
  const out = replay([
    msg(0, state('thinking', { query: 'First?' })), msg(10, { type: 'reply_card', text: 'First answer.', query: 'First?', duration_ms: 200 }), msg(800, state('idle')),
    msg(1000, state('thinking', { query: 'Second?' })), { t: 1100, op: 'query' },
    msg(1200, { type: 'reply_card', text: table, query: 'Second?', duration_ms: 200 }), { t: 2000, op: 'query' },
    msg(3000, state('thinking')), msg(3200, state('idle')), { t: 3300, op: 'query' },
    msg(4000, state('thinking', { query: 'Third?' })), msg(4100, { type: 'reply_card', text: '', query: 'Third?' }), { t: 4300, op: 'query' },
    msg(5000, state('thinking', { query: 'Fourth?' })), msg(5100, state('idle')), { t: 5200, op: 'query' },
  ]);
  // The voice answers an empty result with idle alone: the waiting bubble must not stay.
  const silent = out.at(-1);
  assert.deepEqual([silent.card.query, silent.card.thinking, silent.thread.earlier], ['Second?', false, ['First?']], 'an answer of nothing leaves the thread as it was');
  const alone = replay([msg(0, state('thinking', { query: 'Only?' })), msg(300, state('idle')), { t: 400, op: 'query' }]);
  assert.equal(alone[2].card.active, false, 'a first question with no answer closes the card');
  assert.ok(alone[1].posts.includes('thread_end') && !alone[1].posts.includes('stop'), 'and ends the thread quietly');
  const [, , , , waiting, , whole, , , hushed, , , empty] = out;
  assert.deepEqual(waiting.thread.earlier, ['First?'], 'the first turn stays while the follow-up thinks');
  assert.equal(waiting.card.query, 'Second?', 'the new user bubble is added under it');
  assert.equal(waiting.card.thinking, true, 'with the thinking bubble');
  assert.deepEqual(whole.card.rows, [['Mon', 'Gym']], 'a reply with a table keeps its table');
  assert.deepEqual(whole.thread.earlier, ['First?'], 'and the order stays first, then second');
  assert.deepEqual(hushed.thread.earlier, ['First?'], 'a follow-up that hears nothing adds no bubble');
  assert.equal(hushed.card.query, 'Second?');
  assert.deepEqual(empty.thread.earlier, ['First?'], 'an empty reply adds no bubble either');
  assert.equal(empty.card.query, 'Second?', 'the thread is as it was');
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const one = await reply(pill, 'First answer is short.', 'First question?');
    assert.equal(one.at(one.card[0] + 5, one.card[1] + one.card[3] / 2)[3], 0, 'no box is drawn behind the thread');
    const top = one.card[1] + one.layers.viewport[1];
    // The first turn's bubbles end above the 25 pt of clear space and, once the reply is
    // finished, above its 26 pt thumbs row. The thumbs move to the newest reply, so they are left out.
    const end = one.layers.content_h - 25 - (one.layers.thumbs.length ? 26 : 0);
    const before = [];
    for (let dy = 0; dy < end; dy += 3) before.push([dy, ink(one, one.card[0] + 20, one.card[0] + 330, top + dy, 3, CLEAR)]);
    assert.ok(before.some(([, v]) => v > 0.02), 'the first turn draws solid bubbles');
    const two = await reply(pill, 'Second answer is short.', 'Second question?');
    assert.equal(two.turns, 2, 'the same column now holds two turns');
    assert.ok(two.layers.content_h > one.layers.content_h + 40, 'the new bubbles are added under the old ones');
    assert.ok(Math.abs(two.card[1] + two.card[3] - one.card[1] - one.card[3]) < 0.01, 'the column grows upward on a fixed bottom');
    const top2 = two.card[1] + two.layers.viewport[1];
    const drifted = before.filter(([dy, v]) => Math.abs(ink(two, two.card[0] + 20, two.card[0] + 330, top2 + dy, 3, CLEAR) - v) > 0.02);
    assert.equal(drifted.length, 0, `every earlier bubble row is where it was (${drifted.length} rows moved)`);
  });
});

test('the thread glides to the newest message and follows the reply as it appears', { timeout: 90_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const s0 = await longThread(pill, 1, 420);
    const max0 = s0.layers.content_h - s0.layers.view_h;
    assert.ok(s0.layers.scroll > max0 - 60, 'the first reply already shows its end');
    await debug(pill, { debug: 'trace' });
    pill.send(state('thinking', { query: 'Next question?' }));
    await sleep(700);
    const { trace } = await debug(pill, { debug: 'trace' });
    const end = await snapshot(pill);
    const moves = trace.filter((p, i) => i === 0 || p[1] !== trace[i - 1][1]);
    const [first, last] = [moves[0], moves.at(-1)];
    const travel = last[1] - first[1];
    assert.ok(end.layers.content_h > s0.layers.content_h, 'the new bubble made the thread taller');
    assert.ok(travel > 20, `the view moved toward the newest message (${travel} pt)`);
    assert.ok(moves.length >= 4, `an eased move has several frames, not one jump (${moves.length})`);
    const biggest = Math.max(...moves.slice(1).map((p, i) => Math.abs(p[1] - moves[i][1])));
    assert.ok(biggest < travel * 0.7, `no single frame carries the whole move (${biggest} of ${travel})`);
    assert.ok(last[0] - first[0] <= 340, `the glide takes at most 300 ms (${last[0] - first[0]} ms)`);
    const half = moves.find((p) => p[0] - first[0] >= 150);
    assert.ok(half && (half[1] - first[1]) / travel > 0.6, 'it eases out: most of the distance is covered by the halfway point');
    assert.ok(end.layers.scroll >= end.layers.content_h - end.layers.view_h - 6, 'and it ends on the newest message');
    // The reply appears slowly, and the view keeps its newest words in sight.
    pill.send(state('speaking', { duration_ms: 12000 }));
    pill.send({ type: 'reply_card', text: words(420, 'slow'), query: 'Next question?', duration_ms: 12000 });
    const seen = [];
    for (let i = 0; i < 4; i += 1) { await sleep(2500); seen.push((await snapshot(pill)).layers); }
    assert.ok(seen.every((l) => l.following), 'the view keeps following');
    assert.ok(seen[3].scroll > seen[1].scroll + 30, `the view moves down as the reply appears (${seen.map((l) => Math.round(l.scroll))})`);
    // The wheel takes over: the view stays put until the next turn starts.
    const held = await scrollTo(pill, seen[3].scroll - 250);
    assert.equal(held.layers.following, false, 'a wheel scroll up stops the follow');
    await sleep(2500);
    const later = await snapshot(pill);
    assert.ok(Math.abs(later.layers.scroll - held.layers.scroll) < 1, `the view stays where the user put it (${held.layers.scroll} then ${later.layers.scroll})`);
    pill.send(state('idle'));
    pill.send(state('thinking', { query: 'Another question?' }));
    await sleep(700);
    const again = await snapshot(pill);
    assert.equal(again.layers.following, true, 'the next turn follows again');
    assert.ok(again.layers.scroll > held.layers.scroll + 100, 'and the view glides back to the newest message');
  });
});

test('an overflowing thread fades at the top and bottom and never shows a scrollbar', { timeout: 90_000 }, async () => {
  const read = (file) => readFileSync(new URL(`../../../../ui/src/native/${file}`, import.meta.url), 'utf8');
  const [src, parts] = [read('card_layers.rs'), read('thread/column_parts/mod.rs')];
  assert.match(parts, /FADE_TOP: f64 = 22\.0/, 'the top fade is 22 pt');
  assert.match(parts, /FADE_BOTTOM: f64 = 26\.0/, 'the bottom fade is 26 pt');
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const s = await longThread(pill);
    const max = s.layers.content_h - s.layers.view_h;
    const at = async (v) => scrollTo(pill, v);
    const topEnd = await at(0);
    const bottomEnd = await at(max + 50);
    const middle = await at(max / 2);
    assert.deepEqual([topEnd.layers.fade_top, topEnd.layers.fade_bottom], [false, true], 'at the very top only the bottom fades');
    assert.deepEqual([bottomEnd.layers.fade_top, bottomEnd.layers.fade_bottom], [true, false], 'at the very bottom only the top fades');
    assert.deepEqual([middle.layers.fade_top, middle.layers.fade_bottom], [true, true], 'in the middle both fade');
    // Pixels: the rows at the edge hold much less ink than the rows past the fade.
    const bg = CLEAR;
    assert.equal(middle.at(middle.card[0] + 5, middle.card[1] + middle.layers.viewport[1] + middle.layers.view_h / 2)[3], 0, 'the long thread has no box behind it either');
    let edge = 0; let deep = 0; let edgeB = 0; let deepB = 0; let n = 0;
    for (let v = max / 2 - 30; v <= max / 2 + 30; v += 6) {
      const m = await at(v);
      const top = m.card[1] + m.layers.viewport[1]; const bottom = top + m.layers.view_h;
      const [x0, x1] = [m.card[0] + 16, m.card[0] + 332];
      edge += ink(m, x0, x1, top + 1, 7, bg); deep += ink(m, x0, x1, top + 34, 22, bg);
      edgeB += ink(m, x0, x1, bottom - 8, 7, bg); deepB += ink(m, x0, x1, bottom - 60, 26, bg);
      n += 1;
    }
    assert.ok(edge < deep * 0.6, `the top edge fades out (${(edge / n).toFixed(3)} against ${(deep / n).toFixed(3)})`);
    assert.ok(edgeB < deepB * 0.6, `the bottom edge fades out (${(edgeB / n).toFixed(3)} against ${(deepB / n).toFixed(3)})`);
    // The very top of the thread keeps all its ink: nothing is faded there.
    const first = await at(0);
    assert.ok(ink(first, first.card[0] + 16, first.card[0] + 332, first.card[1] + first.layers.viewport[1] + 8, 40, bg) > 0.005, 'text at the very top is fully drawn');
    // No scrollbar: the right edge holds no track or thumb, at any position.
    for (const v of [0, max / 2, max]) {
      const m = await at(v);
      const x = m.card[0] + m.card[2] - 5;
      assert.ok(ink(m, x, x + 2, m.card[1] + m.layers.viewport[1] + 14, m.layers.view_h - 28, bg) < 0.01, `no scrollbar track or thumb at ${Math.round(v)}`);
    }
  });
  assert.doesNotMatch(src, /NSScroller|NSScrollView|hasVerticalScroller/, 'the card draws its own layers and has no scroll view');
});

test('no bubble ever passes under the message bar strip at any scroll position', { timeout: 90_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const s = await longThread(pill, 3, 120);
    const max = s.layers.content_h - s.layers.view_h;
    assert.deepEqual(s.layers.viewport.slice(0, 2), [0, 6], 'the scrolling area starts under the 6 pt top margin; there is no capsule');
    const base = await scrollTo(pill, 0);
    const c = corner(base);
    const bg = base.at(c.cap.x - 8, c.cap.y + 12)[0];
    // The bar has no clear gap above it: the thread fades into the bar's top line over the last
    // 26 pt, so faded ink can touch it. In the 3 pt right above, the fade lets through at most
    // 3/26 of full ink. Measured with the render probe: 27 of 255 in both themes (bound 29), so 36.
    const FADED = 36;
    const rects = [
      ['the strip', [c.cap.x, c.cap.y, c.cap.w, c.cap.h], 8],
      ['the gap on its left', [c.cap.x - 6, c.cap.y, 6, c.cap.h], 8],
      ['the faded rows right above it', [c.cap.x, c.cap.y - 3, c.cap.w, 3], FADED],
    ];
    const grab = (shot, r) => { const v = []; for (let y = r[1]; y < r[1] + r[3]; y += 1) for (let x = r[0]; x < r[0] + r[2]; x += 1) v.push(shot.at(x, y)[0]); return v; };
    const reference = grab(base, rects[0][1]);
    const positions = [];
    for (let v = 0; v <= max + 40; v += Math.max(37, max / 14)) positions.push(v);
    for (const v of positions) {
      const m = await scrollTo(pill, v);
      const [x, y] = [m.card[0] - base.card[0], m.card[1] - base.card[1]];
      assert.deepEqual([x, y], [0, 0], 'the card itself does not move');
      const now = grab(m, rects[0][1]);
      const moved = now.filter((p, i) => Math.abs(p - reference[i]) > 8).length;
      assert.equal(moved, 0, `scroll ${Math.round(v)}: nothing changes inside the strip rectangle`);
      for (const [name, r, tolerance] of rects.slice(1)) assert.equal(grab(m, r).filter((p) => Math.abs(p - bg) > tolerance).length, 0, `scroll ${Math.round(v)}: ${name} holds no ink past ${tolerance} of 255`);
    }
  });
});

test('the thread keeps twelve turns and closing the card frees them all', { timeout: 120_000 }, async () => {
  const ops = [];
  for (let i = 1; i <= 13; i += 1) {
    const t = i * 1000;
    ops.push(msg(t, state('thinking', { query: `Q${i}` })), msg(t + 10, { type: 'reply_card', text: `A${i}`, query: `Q${i}`, duration_ms: 100 }), msg(t + 600, state('idle')));
    if (i === 12 || i === 13) ops.push({ t: t + 700, op: 'query' });
  }
  const out = replay(ops);
  const [twelve, thirteen] = out.filter((o) => o.op === undefined && o.thread && o.t % 1000 === 700);
  assert.equal(twelve.thread.earlier.length + 1, 12, 'twelve turns are kept');
  assert.equal(thirteen.thread.earlier.length + 1, 12, 'the 13th turn does not make thirteen');
  assert.deepEqual([thirteen.thread.earlier[0], thirteen.card.query], ['Q2', 'Q13'], 'the oldest turn dropped off the top');
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    let s;
    for (let i = 1; i <= 13; i += 1) {
      s = await reply(pill, `Answer number ${i}.`, `Question ${i}?`, { settle: 250 });
      assert.ok(s.turns <= 12, `turn ${i}: at most 12 turns (${s.turns})`);
      assert.ok(s.layers.bubbles <= 12, `turn ${i}: at most 12 bubble sets (${s.layers.bubbles})`);
    }
    assert.equal(s.turns, 12);
    assert.equal(s.layers.bubbles, 12, 'twelve bubble layers are alive');
    await debug(pill, { debug: 'key', name: 'cancel' });
    await sleep(900);
    const closed = await snapshot(pill);
    assert.equal(closed.card, null, 'the card is closed');
    assert.equal(closed.turns, 0, 'no turn is kept');
    assert.deepEqual([closed.layers.bubbles, closed.layers.content_h], [0, 0], 'every bubble layer is gone');
  });
});
