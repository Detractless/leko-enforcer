// Term hints in Maeve's reply bubbles: dotted underlines under Leko terms and the click-through
// tooltip with each term's definition. Runs against a live debug pill on screen.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { ROOT, actionsFrom, children, click, debug, footprintBytes, mid, openFiles, place, reply, sleep, snapshot, waitFor, withDebugPill } from '../pill-probe.mjs';

const MB = 1024 * 1024;
const TERMS = JSON.parse(readFileSync(join(ROOT, 'docs/vocab/leko-terms.json'), 'utf8')).terms;
const said = (id) => TERMS.find((t) => t.id === id).tooltip;
const LONGEST = TERMS.reduce((a, b) => (b.tooltip.length > a.tooltip.length ? b : a));
const RICH = 'Topic-Detected Websites share one theme. Every rule has a target and a schedule. A penalty closes the app, a seal keeps it safe and a pass is a break. Write a Custom Website Rule in your words or plan around a Pomodoro Schedule.';
const PLAIN = 'Sure. Here is the plan for the day: start with the first task, keep the second for after lunch, and leave the rest for tomorrow.';
const ALT = ['a', 'an', 'the', 'one', 'some', 'every', 'another', 'two'];
const wrapText = (k) => Array.from({ length: 16 }, (_, i) => `${ALT[(i * 3 + k) % 8]} policy pack and ${ALT[(i + k * 5) % 8]} custom rule`).join(' then ') + ' end';
/** Keep this far inside the thread view, clear of the top and bottom fades. */
const FADE = 30;

/** The pill's term report (marks, view, tooltip, lookups) plus the tooltip's own pixels. */
async function hints(pill, extra = {}) {
  const r = await debug(pill, { debug: 'terms', ...extra });
  return { ...r.terms, pixels: r.tooltip_pixels };
}
const move = (pill, p) => debug(pill, { debug: 'mouse', kind: 'moved', x: p.x, y: p.y });
const centre = (m) => ({ x: m.rect[0] + m.rect[2] / 2, y: m.rect[1] + m.rect[3] / 2 });
const safe = (t, m) => m.rect[1] >= t.view[1] + FADE && m.rect[1] + m.rect[3] + 4 <= t.view[1] + t.view[3] - FADE;
const seen = (t) => t.marks.filter((m) => safe(t, m));
/** A thread spot with no term under it: the left padding, halfway down the view. */
const blank = (t) => ({ x: t.view[0] + 6, y: t.view[1] + t.view[3] / 2 });
/** The card's top strip, above the thread. */
const strip = (t) => ({ x: t.view[0] + 40, y: t.view[1] - 6 });
const front = () => spawnSync('lsappinfo', ['info', '-only', 'name', spawnSync('lsappinfo', ['front'], { encoding: 'utf8' }).stdout.trim()], { encoding: 'utf8' }).stdout.trim();
/** CPU time of a process in milliseconds, from ps (10 ms steps). */
const cpuMs = (pid) => { const [m, s] = spawnSync('ps', ['-o', 'time=', '-p', String(pid)], { encoding: 'utf8' }).stdout.trim().split(':'); return Math.round((Number(m) * 60 + Number(s)) * 1000); };
/** Seconds since the last real key or pointer input, from the HID system. */
const inputIdleS = () => Number(/"HIDIdleTime" = (\d+)/.exec(spawnSync('ioreg', ['-c', 'IOHIDSystem', '-d', '4'], { encoding: 'utf8' }).stdout)?.[1] || 0) / 1e9;
const closeCard = async (pill) => { pill.send({ type: 'card_dismiss' }); await sleep(1500); };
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

test('every ladder term in a reply gets its own tooltip', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    await reply(pill, Array(20).fill(RICH).join('\n\n'), 'What can I do?', { settle: 700 });
    let t = await hints(pill);
    const marks = seen(t);
    const first = marks[0];
    const second = marks.find((m) => m.term !== first.term);
    assert.ok(first && second && ['penalty', 'custom_website_rule'].every((id) => marks.some((m) => m.term === id)), 'different terms are in view, Penalty and Custom Website Rule among them');
    await move(pill, centre(first));
    t = await hints(pill);
    assert.equal(t.tooltip?.shown, true, 'the tooltip shows on a term');
    assert.equal(t.tooltip.text, said(first.term), `the ${first.term} definition from the term file`);
    await move(pill, centre(second));
    t = await hints(pill);
    assert.deepEqual([t.tooltip.shown, t.tooltip.text], [true, said(second.term)], 'moving to the next term swaps the text');
    for (const m of marks) await move(pill, centre(m));
    t = await hints(pill);
    assert.equal(t.tooltip.text, said(marks.at(-1).term), 'one tooltip follows the pointer along the terms');
    assert.equal(typeof t.tooltip, 'object', 'there is a single tooltip');
    await move(pill, blank(t));
    assert.equal((await hints(pill)).tooltip.shown, false, 'leaving the term hides it');
    await move(pill, centre(first));
    await move(pill, strip(t));
    assert.equal((await hints(pill)).tooltip.shown, false, 'moving onto the top strip hides it');
    await move(pill, centre(first));
    assert.equal((await hints(pill)).tooltip.shown, true);
    const before = (await snapshot(pill)).scroll;
    await debug(pill, { debug: 'scroll', dy: before > 0 ? 60 : -60 });
    await sleep(500);
    assert.notEqual((await snapshot(pill)).scroll, before, 'the thread scrolled');
    assert.equal((await hints(pill)).tooltip.shown, false, 'scrolling hides it');
    t = await hints(pill);
    await move(pill, centre(seen(t)[0]));
    assert.equal((await hints(pill)).tooltip.shown, true);
    await closeCard(pill);
    t = await hints(pill);
    assert.deepEqual([t.tooltip_made, t.marks.length, t.layers, t.shown], [false, 0, 0, null], 'closing the card frees the tooltip and the underlines');
  });
});

test('the tooltip is monochrome readable and stays on screen', { timeout: 180_000 }, async () => {
  for (const theme of ['dark', 'light']) {
    await withDebugPill(async (pill) => {
      const v = (await snapshot(pill)).visible;
      const w = (await snapshot(pill)).slot[2];
      const corners = [['bottom-left', v[0] + 2, v[1] + v[3] - 50], ['top-right', v[0] + v[2] - w - 2, v[1] + 20]];
      for (const [where, x, y] of corners) {
        await debug(pill, { debug: 'slot', x: Math.round(x), y: Math.round(y) });
        await sleep(200);
        await reply(pill, `${RICH} The longest one: ${LONGEST.forms[0]}.`, 'Terms?', { settle: 700 });
        let t = await hints(pill);
        const marks = seen(t);
        const long = marks.find((m) => m.term === LONGEST.id) || t.marks.find((m) => m.term === LONGEST.id);
        if (long && safe(t, long)) {
          await move(pill, centre(long));
          t = await hints(pill);
          const tip = t.tooltip;
          assert.equal(tip.text, LONGEST.tooltip, `${theme}: the longest definition shows`);
          assert.ok(tip.font_pt >= 11, `${theme}: ${tip.font_pt} pt text, at least 11`);
          assert.ok(tip.frame[2] <= 240, `${theme}: ${tip.frame[2]} wide, at most 240`);
          assert.equal(tip.fits, true, `${theme}: every line of the longest definition fits, nothing cut off`);
          assert.ok(t.pixels.drawn > 0, `${theme}: the tooltip drew`);
          assert.equal(t.pixels.tinted, 0, `${theme}: every tooltip pixel is a neutral gray`);
        }
        const outer = marks.reduce((a, b) => (where === 'bottom-left' ? (b.rect[0] < a.rect[0] ? b : a) : (b.rect[0] + b.rect[2] > a.rect[0] + a.rect[2] ? b : a)));
        await move(pill, centre(outer));
        t = await hints(pill);
        const f = t.tooltip.frame;
        assert.equal(t.tooltip.text, said(outer.term));
        assert.ok(f[0] >= v[0] && f[1] >= v[1] && f[0] + f[2] <= v[0] + v[2] && f[1] + f[3] <= v[1] + v[3],
          `${theme} ${where}: tooltip ${JSON.stringify(f)} stays inside the screen ${JSON.stringify(v)}`);
        console.log(`# tooltip ${theme} ${where}: ${JSON.stringify(f)}, ${t.tooltip.font_pt} pt`);
        await closeCard(pill);
      }
    }, { theme });
  }
});

test('a tooltip never takes clicks or focus', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const app = front();
    await reply(pill, RICH, 'Rules?', { settle: 700 });
    let t = await hints(pill);
    const mark = seen(t)[0];
    await move(pill, centre(mark));
    t = await hints(pill);
    assert.deepEqual([t.tooltip.shown, t.tooltip.ignores_mouse, t.tooltip.is_key, t.tooltip.can_become_key], [true, true, false, false],
      'the tooltip shows, lets clicks through and can never become the key window');
    const look = (s) => JSON.stringify([s.card !== null, s.state, s.menu.open, s.turns]);
    let from = actionsFrom(pill).length;
    await click(pill, blank(t));
    await sleep(200);
    const blankDid = [actionsFrom(pill, from), look(await snapshot(pill))];
    from = actionsFrom(pill).length;
    await click(pill, centre(mark));
    await sleep(200);
    const termDid = [actionsFrom(pill, from), look(await snapshot(pill))];
    assert.deepEqual(termDid, blankDid, 'a click on a term does what a click on the bubble does');
    await move(pill, centre(mark));
    const through = await debug(pill, { debug: 'mouse', kind: 'moved', x: t.view[0] - 200, y: t.view[1] - 200 });
    assert.equal(through.through, true, 'away from the card and pill the panel stays click-through');
    assert.equal(front(), app, 'the app in front stays in front');
    assert.equal((await hints(pill)).tooltip.is_key, false, 'the tooltip never became key');
  });
});

test('the pill and the card stay on their exact spot while a tooltip shows and hides', { timeout: 120_000 }, async () => {
  for (const where of ['bottom', 'top']) {
    await withDebugPill(async (pill) => {
      await place(pill, where);
      await reply(pill, RICH, 'Rules?', { settle: 700 });
      const t = await hints(pill);
      const spot = (s) => JSON.stringify([s.win, s.slot, s.capsule, s.card, s.anchor.capsule.live]);
      await move(pill, blank(t));
      const home = spot(await snapshot(pill));
      for (const m of seen(t).slice(0, 4)) {
        await move(pill, centre(m));
        assert.equal((await hints(pill)).tooltip.shown, true);
        assert.equal(spot(await snapshot(pill)), home, `${where}: nothing moved while the ${m.term} tooltip shows`);
        await move(pill, blank(t));
        assert.equal((await hints(pill)).tooltip.shown, false);
        assert.equal(spot(await snapshot(pill)), home, `${where}: nothing moved after it hid`);
      }
    }, { theme: 'dark' });
  }
});

test('memory stays at or under 12 MB idle and 14 MB after thirty tooltips', { timeout: 300_000 }, async () => {
  await withDebugPill(async (pill) => {
    await sleep(8000);
    const pid = pill.child.pid;
    const idle = footprintBytes(pid);
    assert.ok(idle <= 12 * MB, `idle footprint ${(idle / MB).toFixed(2)} MB must be at most 12 MB`);
    const missed = [];
    for (let n = 1; n <= 30; n += 1) {
      const query = `Question ${n}?`;
      pill.send({ type: 'state', state: 'thinking', query });
      pill.send({ type: 'state', state: 'speaking', duration_ms: 60 });
      pill.send({ type: 'reply_card', text: `${n}. ${RICH}`, query, duration_ms: 60 });
      await sleep(160);
      pill.send({ type: 'state', state: 'idle' });
      let t, last = ''; // Hover only once the marks stop moving: a fresh card grows open first.
      await waitFor(async () => { t = await hints(pill); const now = JSON.stringify([t.view, t.marks.map((m) => m.rect)]); const done = t.marks.length > 0 && now === last; last = now; return done; }, 10000, 150);
      const m = seen(t).at(-1) || t.marks.at(-1);
      await move(pill, centre(m));
      if (!(await hints(pill)).tooltip?.shown) missed.push(n);
      await move(pill, blank(t));
      if (n % 6 === 0) await closeCard(pill);
    }
    assert.deepEqual(missed, [], 'thirty tooltips were shown and hidden (the list names the replies whose tooltip did not show)');
    await sleep(3000);
    const after = footprintBytes(pid);
    assert.ok(after <= 14 * MB, `footprint after 30 replies and 30 tooltips ${(after / MB).toFixed(2)} MB must be at most 14 MB`);
    assert.deepEqual(children(pid), [], 'no child process');
    assert.doesNotMatch(openFiles(pid), /WebKit\.framework/, 'WebKit is never loaded');
    console.log(`# footprint idle ${(idle / MB).toFixed(2)} MB, after 30 tooltips ${(after / MB).toFixed(2)} MB`);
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
    pill.send({ type: 'state', state: 'thinking', query: 'Rules?' }); pill.send({ type: 'reply_card', text: RICH, query: 'Rules?' });
    await sleep(1200); pill.send({ type: 'state', state: 'idle' }); await sleep(600);
    let t = await hints(pill);
    const settled = async (what) => {
      await sleep(1500); const a = (await snapshot(pill)).next_wake; await sleep(400);
      assert.equal((await snapshot(pill)).next_wake, a, `${what}: no timer keeps re-arming`); return a; };
    await move(pill, blank(t));
    const plain = await settled('pointer on the card');
    await move(pill, centre(seen(t)[0]));
    assert.equal((await hints(pill)).tooltip.shown, true, 'the pointer rests on a term');
    assert.equal(await settled('pointer on a term'), plain, 'a tooltip adds no timer');
    const pid = pill.child.pid; await sleep(2000);
    let used = null; // "The pointer still": a window counts only when no real key or pointer input came in it.
    for (let k = 0; k < 8 && used === null; k += 1) { const before = cpuMs(pid); await sleep(30_000); if (inputIdleS() >= 30) used = cpuMs(pid) - before; }
    assert.notEqual(used, null, 'the real keyboard and pointer stayed still for one 30 s window');
    t = await hints(pill);
    assert.ok(t.marks.length > 0 && t.tooltip.shown, 'the terms and the tooltip stayed on screen');
    assert.ok(used <= 30, `${used} ms of CPU in 30 s with a tooltip showing, at most 30`);
    console.log(`# cpu at rest with a tooltip: ${used} ms in 30 s`);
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
    assert.deepEqual([t.marks.length, t.layers, t.tooltip_made], [0, 0, false], 'no underline layer and no tooltip object');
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
      assert.ok(t.marks.length > 0 && t.layers > 0 && t.tooltip.shown, 'underlines and a tooltip before closing');
      if (close === 'dismiss') await closeCard(pill);
      else { await debug(pill, { debug: 'key', name: 'cancel' }); await debug(pill, { debug: 'key', name: 'cancel' }); await sleep(1500); }
      t = await hints(pill);
      assert.deepEqual([t.marks.length, t.layers, t.tooltip_made, t.shown], [0, 0, false, null], `closing by ${close} frees everything`);
    }
  });
});
