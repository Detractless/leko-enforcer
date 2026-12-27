// Term hints in Maeve's reply bubbles: dotted underlines under Leko terms, the hover tint, and
// the memory and quiet budgets. Runs against a live debug pill on screen.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { ROOT, children, debug, footprintBytes, mid, openFiles, place, reply, sleep, snapshot, waitFor, withDebugPill } from '../pill-probe.mjs';
import { FADE, PLAIN, RICH, blank, centre, closeCard, hints, move, safe, seen } from '../term-probe.mjs';

const MB = 1024 * 1024;
/** The marks once a new reply has landed and stopped moving: a fresh card grows open first, and the marks of the reply before are still in the report until the new bubble is laid out. */
async function settled(pill, before) {
  let t, last = '';
  await waitFor(async () => { t = await hints(pill); const now = JSON.stringify([t.view, t.marks.map((m) => m.rect)]); const done = t.marks.length > 0 && t.marks.length !== before && now === last; last = now; return done; }, 10000, 150);
  return t;
}
const ALT = ['a', 'an', 'the', 'one', 'some', 'every', 'another', 'two'];
const wrapText = (k) => Array.from({ length: 16 }, (_, i) => `${ALT[(i * 3 + k) % 8]} policy pack and ${ALT[(i + k * 5) % 8]} custom rule`).join(' then ') + ' end';
/** CPU time of a process in milliseconds, from ps (10 ms steps). */
const cpuMs = (pid) => { const [m, s] = spawnSync('ps', ['-o', 'time=', '-p', String(pid)], { encoding: 'utf8' }).stdout.trim().split(':'); return Math.round((Number(m) * 60 + Number(s)) * 1000); };
/** Seconds since the last real key or pointer input, from the HID system. */
const inputIdleS = () => Number(/"HIDIdleTime" = (\d+)/.exec(spawnSync('ioreg', ['-c', 'IOHIDSystem', '-d', '4'], { encoding: 'utf8' }).stdout)?.[1] || 0) / 1e9;
/** Pieces of one found term that sit on two different lines. */
function wrapped(t) {
  const by = new Map();
  for (const m of t.marks) by.set(m.span, [...(by.get(m.span) || []), m]);
  return [...by.values()].filter((g) => g.length === 2 && g[0].line_y !== g[1].line_y);
}
/** Left and right ink edge of the word under `m` in a shot without underlines, inside its own advance so a near neighbour never counts. */
function inkSpan(shot, m) {
  const [px, pts, count] = [1 / shot.scale, [], new Map()];
  for (let y = m.rect[1]; y < m.baseline; y += px) {
    for (let x = m.rect[0]; x < m.rect[0] + m.rect[2]; x += px) { const c = shot.at(x, y); pts.push([x, c]); count.set(c.join(), (count.get(c.join()) || 0) + 1); }
  }
  const bg = [...count.entries()].sort((a, b) => b[1] - a[1])[0][0].split(',').map(Number);
  const ink = pts.filter(([, c]) => c.some((v, i) => Math.abs(v - bg[i]) > 12)).map(([x]) => x);
  /** Ink pixels of the word's span on the pixel row at `y`. */
  const inked = (y) => pts.length && Array.from({ length: Math.ceil((m.ink[1] - m.ink[0]) * shot.scale) }, (_, i) => shot.at(m.ink[0] + i * px, y)).filter((c) => c.some((v, i) => Math.abs(v - bg[i]) > 40)).length;
  return Object.assign([Math.min(...ink), Math.max(...ink) + px], { inked });
}

test('underlines sit under their words and the bubble size does not change', { timeout: 180_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    let t;
    let pair;
    for (let k = 0; k < 6 && !pair; k += 1) {
      if (k) await closeCard(pill);
      await reply(pill, wrapText(k), `Wrap ${k}?`, { settle: 700 });
      t = await hints(pill);
      for (const g of wrapped(t)) {
        const dy = Math.round(t.view[1] + t.view[3] / 2 - 10 - g[0].rect[1]);
        if (dy) { await debug(pill, { debug: 'scroll', dy }); await sleep(700); }
        t = await hints(pill);
        pair = wrapped(t).find((h) => h[0].span === g[0].span && h.every((m) => safe(t, m)));
        if (pair) break;
      }
    }
    assert.ok(pair, 'a two-word term wrapped onto two lines inside the view');
    assert.ok(pair[1].rect[0] < pair[0].rect[0], 'the second piece starts the next line');
    const on = await snapshot(pill);
    await hints(pill, { enabled: false });
    await sleep(300);
    const off = await snapshot(pill);
    assert.equal((await hints(pill)).marks.length, 0, 'switched off, nothing is underlined');
    assert.deepEqual([off.card, off.content_h, off.scroll, off.layers.bubbles], [on.card, on.content_h, on.scroll, on.layers.bubbles],
      'the card, the thread height, the scroll and the bubbles are the same with and without underlines');
    const px = 1 / on.scale;
    const [vx, vy, vw, vh] = t.view;
    const bands = t.marks.map((m) => ({ m, x0: m.rect[0] - 1, x1: m.rect[0] + m.rect[2] + 1, y0: m.line_y - 1, y1: m.line_y + 1.5, xs: [] }));
    const stray = [];
    for (let y = vy + FADE; y < vy + vh - FADE; y += px) {
      for (let x = vx; x < vx + vw; x += px) {
        const a = on.at(x, y);
        const b = off.at(x, y);
        if (Math.max(...a.map((v, i) => Math.abs(v - b[i]))) <= 6) continue;
        const band = bands.find((d) => x >= d.x0 && x <= d.x1 && y >= d.y0 && y <= d.y1);
        if (band) band.xs.push(x); else stray.push([x, y]);
      }
    }
    assert.deepEqual(stray.slice(0, 5), [], `only underline pixels differ (${stray.length} stray): the text and its line breaks are untouched`);
    const checked = bands.filter((d) => safe(t, d.m));
    assert.ok(checked.length >= 6, `${checked.length} underlines checked`);
    for (const d of checked) {
      assert.ok(d.xs.length > 0, `a dotted line is drawn under ${d.m.term} at y ${d.m.line_y}`);
      const [u0, u1] = [Math.min(...d.xs), Math.max(...d.xs) + px];
      const span = inkSpan(off, d.m);
      const [i0, i1] = span;
      // Letters with no descender sit on the baseline and leave the underline's row clear.
      if (d.m.term === 'custom_website_rule') assert.ok(span.inked(d.m.baseline - 0.25) > 0 && span.inked(Math.floor(d.m.line_y * on.scale) / on.scale + 0.25) === 0, `${d.m.term} at y ${d.m.line_y}: the line sits right under the letters`);
      assert.ok(Math.abs(u0 - i0) <= 1 && Math.abs(u1 - i1) <= 1,
        `${d.m.term} at y ${d.m.line_y}: underline ${u0.toFixed(1)}..${u1.toFixed(1)} lies under the word ${i0.toFixed(1)}..${i1.toFixed(1)} within 1 (pen ${d.m.rect[0].toFixed(1)}+${d.m.rect[2].toFixed(1)}, ink ${d.m.ink})`);
    }
    const back = await hints(pill, { enabled: true });
    await sleep(300);
    assert.deepEqual(back.marks.map((m) => m.rect), t.marks.map((m) => m.rect), 'switching back puts every underline in the same place');
    console.log(`# term underlines: ${checked.length} checked within 1 pt, wrapped ${pair[0].term} on two lines`);
  });
});

test('memory stays at or under 18 MB idle and 20 MB after thirty term hovers', { timeout: 300_000 }, async () => {
  await withDebugPill(async (pill) => {
    await sleep(8000);
    const pid = pill.child.pid;
    const idle = footprintBytes(pid);
    assert.ok(idle <= 18 * MB, `idle footprint ${(idle / MB).toFixed(2)} MB must be at most 18 MB`);
    const missed = [];
    for (let n = 1; n <= 30; n += 1) {
      const query = `Question ${n}?`;
      const before = (await hints(pill)).marks.length;
      pill.send({ type: 'state', state: 'thinking', query });
      pill.send({ type: 'state', state: 'speaking', duration_ms: 60 });
      pill.send({ type: 'reply_card', text: `${n}. ${RICH}`, query, duration_ms: 60 });
      await sleep(160);
      pill.send({ type: 'state', state: 'idle' });
      const t = await settled(pill, before); // Hover only once the new reply's marks are there and stop moving.
      const m = seen(t).at(-1) || t.marks.at(-1);
      const target = centre(m);
      await move(pill, target);
      const after = await hints(pill);
      if (after.hot === null) {
        const s = await snapshot(pill); // Facts for the next run: what the report said when the hover did not light.
        missed.push({ n, marks: t.marks.length, inView: seen(t).length, target, hot: after.hot, hotLayers: after.hot_layers, marksNow: after.marks.length, view: after.view, card: s.card, scroll: s.scroll });
      }
      await move(pill, blank(t));
      if (n % 6 === 0) await closeCard(pill);
    }
    assert.deepEqual(missed.map((x) => x.n), [], `${JSON.stringify(missed)}\nthirty term hovers lit and cleared a term (the list names the replies whose hover did not light)`);
    await sleep(3000);
    const after = footprintBytes(pid);
    assert.ok(after <= 20 * MB, `footprint after 30 replies and thirty term hovers ${(after / MB).toFixed(2)} MB must be at most 20 MB`);
    // Hover-only phase: one open card, thirty hovers on its term, so a per-hover leak shows on its own.
    const shownBefore = (await hints(pill)).marks.length;
    pill.send({ type: 'reply_card', text: `31. ${RICH}`, query: 'Question 31?', duration_ms: 60 });
    const t = await settled(pill, shownBefore);
    await sleep(3000);
    const before = footprintBytes(pid);
    const m = seen(t).at(-1) || t.marks.at(-1);
    for (let n = 1; n <= 30; n += 1) { await move(pill, centre(m)); await move(pill, blank(t)); }
    await sleep(3000);
    const hovered = footprintBytes(pid);
    const delta = (hovered - before) / MB;
    console.log(`# footprint idle ${(idle / MB).toFixed(2)} MB, after 30 replies ${(after / MB).toFixed(2)} MB, before hovers ${(before / MB).toFixed(2)} MB, after thirty term hovers ${(hovered / MB).toFixed(2)} MB (delta ${delta.toFixed(2)} MB)`);
    assert.ok(hovered <= 20 * MB, `footprint after thirty term hovers ${(hovered / MB).toFixed(2)} MB must be at most 20 MB`);
    assert.ok(delta <= 1.5, `thirty hovers on one card grew the footprint by ${delta.toFixed(2)} MB; at most 1.5 MB`);
    assert.deepEqual(children(pid), [], 'no child process');
    assert.doesNotMatch(openFiles(pid), /WebKit\.framework/, 'WebKit is never loaded');
  });
});

test('the resting pill stays quiet with terms on screen and no timer is added', { timeout: 330_000 }, async () => {
  const dir = join(ROOT, 'ui/src/native/term_hints');
  for (const file of readdirSync(dir).filter((f) => f.endsWith('.rs'))) {
    const code = readFileSync(join(dir, file), 'utf8');
    assert.doesNotMatch(code, /NSTimer|CVDisplayLink|dispatch_after|thread::spawn|sleep\(|afterDelay|performSelector/, `${file} adds no timer, display link or loop`);
  }
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    // A text-only reply: after a spoken one the pill keeps its speaking look, so it is not resting.
    pill.send({ type: 'state', state: 'thinking', query: 'Rules?' }); pill.send({ type: 'reply_card', text: RICH, query: 'Rules?', duration_ms: 60 });
    await sleep(1200); pill.send({ type: 'state', state: 'idle' }); await sleep(600);
    let t = await hints(pill);
    const settled = async (what) => {
      await sleep(1500); const a = (await snapshot(pill)).next_wake; await sleep(400);
      assert.equal((await snapshot(pill)).next_wake, a, `${what}: no timer keeps re-arming`); return a; };
    await move(pill, blank(t));
    const plain = await settled('pointer on the card');
    await move(pill, centre(seen(t)[0]));
    assert.notEqual((await hints(pill)).hot, null, 'the pointer rests on a term');
    assert.equal(await settled('pointer on a term'), plain, 'a hover adds no timer');
    const pid = pill.child.pid; await sleep(2000);
    let used = null; // "The pointer still": a window counts only when no real key or pointer input came in it.
    for (let k = 0; k < 8 && used === null; k += 1) { const before = cpuMs(pid); await sleep(30_000); if (inputIdleS() >= 30) used = cpuMs(pid) - before; }
    assert.notEqual(used, null, 'the real keyboard and pointer stayed still for one 30 s window');
    t = await hints(pill);
    assert.ok(t.marks.length > 0 && t.hot !== null, 'the terms and the tint stayed on screen');
    assert.ok(used <= 30, `${used} ms of CPU in 30 s with a term hovered, at most 30`);
    console.log(`# cpu at rest with a hover: ${used} ms in 30 s`);
    await closeCard(pill);
    const s = await snapshot(pill);
    const lookups = (await hints(pill)).lookups;
    const spots = [mid(s.capsule), { x: t.view[0] + 40, y: t.view[1] + 40 }, { x: s.visible[0] + 10, y: s.visible[1] + 10 }];
    for (let i = 0; i < 20; i += 1) {
      const p = spots[i % spots.length];
      await move(pill, { x: p.x + (i % 4), y: p.y });
    }
    assert.equal((await hints(pill)).lookups, lookups, 'with no card open, pointer moves run no term lookup');
  });
});

test('a reply with no terms adds nothing and closing the thread frees everything', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    await reply(pill, PLAIN, 'Plan?', { settle: 700 });
    let t = await hints(pill);
    for (const p of [blank(t), { x: t.view[0] + 60, y: t.view[1] + t.view[3] - 40 }, { x: t.view[0] + 120, y: t.view[1] + t.view[3] - 50 }]) await move(pill, p);
    t = await hints(pill);
    assert.deepEqual([t.marks.length, t.layers, t.hot_layers], [0, 0, 0], 'no underline layer and no tint');
    await closeCard(pill);
    for (const bad of [{ text: 42 }, {}, { text: null }, { text: '' }]) {
      pill.send({ type: 'reply_card', query: 'Broken?', duration_ms: 60, ...bad });
      await sleep(400);
      assert.equal(pill.child.exitCode, null, `the pill is alive after ${JSON.stringify(bad)}`);
      const s = await snapshot(pill);
      assert.equal(typeof s.win, 'object', 'the pill still answers');
      assert.equal((await hints(pill)).marks.length, 0, 'a malformed card underlines nothing');
      await closeCard(pill);
    }
    for (const close of ['dismiss', 'keys']) {
      await reply(pill, RICH, 'Rules?', { settle: 700 });
      t = await hints(pill);
      await move(pill, centre(seen(t)[0]));
      t = await hints(pill);
      assert.ok(t.marks.length > 0 && t.layers > 0 && t.hot_layers > 0, 'underlines and a tint before closing');
      if (close === 'dismiss') await closeCard(pill);
      else { await debug(pill, { debug: 'key', name: 'cancel' }); await debug(pill, { debug: 'key', name: 'cancel' }); await sleep(1500); }
      t = await hints(pill);
      assert.deepEqual([t.marks.length, t.layers, t.hot_layers, t.hot], [0, 0, 0, null], `closing by ${close} frees everything`);
    }
  });
});
