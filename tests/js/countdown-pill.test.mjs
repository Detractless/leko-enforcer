// Contract page-countdown-pill, AC-001 to AC-007: the time-left notch that snaps to a window edge and
// slides along it, headless with the fake DOM. Test names are kept from the floating pill they replaced.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { makeEnv } from './support/fake-dom-recorder.mjs';

const require = createRequire(import.meta.url);
const { HOST_ID, createCountdown } = require('../../src/blocker-extension/countdown/countdown-circle.js');
const { createPillDrag, siteKey, cleanSpot } = require('../../src/blocker-extension/countdown/pill-drag.js');
const flat = (edge) => edge === 'top' || edge === 'bottom';
// Default spot on a 1000 x 700 window: bottom edge, 16 px from the right corner (1000 - 88 - 16).
const HOME = { edge: 'bottom', pos: 896 };
const flush = () => new Promise((resolve) => setImmediate(resolve));
const answer = (left, limit = 1800) => ({ domain: 'netflix.com', seconds_left: left, limit_seconds: limit });

async function rig({ left = 900, limit = 1800, saved, host = 'www.netflix.com', size = [1000, 700] } = {}) {
  const env = makeEnv();
  const win = env.makeWindow(...size);
  const storage = env.makeStorage(saved || {});
  const drag = createPillDrag({ window: win, storage, hostname: host });
  const countdown = createCountdown({
    document: env.document, pillDrag: drag, hostname: () => host, href: () => 'https://' + host + '/',
    send: () => Promise.resolve(answer(left, limit)), setTimeout: env.ctx.setTimeout, clearTimeout: env.ctx.clearTimeout,
    visible: () => true,
  });
  countdown.start();
  await flush();
  const hostEl = env.document.getElementById(HOST_ID);
  const pill = hostEl.shadow.querySelector('.pill');
  // Where the notch sits: its edge and px along it. It must be flush with that edge.
  const spot = () => {
    const edge = hostEl.getAttribute('data-edge');
    assert.equal(hostEl.style[edge], '0px', 'flush with the ' + edge + ' edge');
    return { edge, pos: parseInt(flat(edge) ? hostEl.style.left : hostEl.style.top, 10) };
  };
  const dragBy = (from, to, id = 1) => {
    pill.fire('pointerdown', { pointerId: id, button: 0, clientX: from[0], clientY: from[1] });
    pill.fire('pointermove', { pointerId: id, clientX: (from[0] + to[0]) / 2, clientY: (from[1] + to[1]) / 2 });
    pill.fire('pointermove', { pointerId: id, clientX: to[0], clientY: to[1] });
    pill.fire('pointerup', { pointerId: id, clientX: to[0], clientY: to[1] });
  };
  return { env, win, storage, drag, hostEl, pill, spot, dragBy };
}

test('the pill shows minutes and seconds and its bar empties', async () => {
  const t = await rig({ left: 600, limit: 1200 });
  assert.equal(t.hostEl.style.width, '88px', 'on the bottom edge: 64 px square notch plus two 12 px shoulders');
  assert.equal(t.hostEl.style.height, '64px');
  assert.equal(t.hostEl.shadow.querySelector('.time').textContent, '10:00');
  assert.ok(t.hostEl.shadow.children[0].textContent.includes('600 13px'), 'time text is 13 px semibold');
  assert.equal(t.hostEl.shadow.querySelector('.bar'), null, 'no bar');
  assert.equal(t.hostEl.shadow.querySelector('.track'), null, 'no track');

  const low = await rig({ left: 59, limit: 1200 });
  assert.equal(low.hostEl.shadow.querySelector('.time').textContent, '0:59');
  assert.equal(low.pill.className, 'pill', 'no red under 1:00');
  const done = await rig({ left: 0, limit: 1200 });
  assert.equal(done.hostEl.shadow.querySelector('.time').textContent, '0:00');

  // On a side edge the same 64 x 64 px square sits flush with the edge and the shoulders stack above and below.
  t.dragBy([900, 690], [995, 350]);
  assert.equal(t.hostEl.getAttribute('data-edge'), 'right');
  assert.equal(t.hostEl.style.width, '64px');
  assert.equal(t.hostEl.style.height, '88px');
});

test('dragging moves the pill and page clicks outside it pass through', async () => {
  const t = await rig();
  assert.deepEqual(t.spot(), HOME, 'starts on the bottom edge, at the right');
  assert.match(t.hostEl.style.cssText, /pointer-events:none/, 'the wrapper never catches page clicks');
  assert.ok(t.hostEl.shadow.children[0].textContent.includes('.pill{') && /pointer-events:auto/.test(t.hostEl.shadow.children[0].textContent));
  assert.deepEqual(Object.keys(t.hostEl.listeners), [], 'no listeners on the wrapper');
  assert.deepEqual(Object.keys(t.env.document.documentElement.listeners), [], 'nothing listens on the page');
  t.dragBy([900, 690], [400, 40]);
  const moved = t.spot();
  assert.deepEqual(moved, { edge: 'top', pos: 400 - 44 }, 'snaps to the nearest edge, centred on the pointer');
  assert.equal(t.hostEl.style.bottom, '', 'the old edge is let go');
  assert.ok(t.env.captures.some((c) => c.on) && t.env.captures.some((c) => !c.on), 'uses pointer capture');
  assert.deepEqual(t.spot(), moved, 'it stays where it was dropped');
  t.dragBy([400, 10], [20, 300]);
  assert.deepEqual(t.spot(), { edge: 'left', pos: 300 - 44 }, 'any of the four edges');
  assert.equal(t.hostEl.style.left, '0px');
  t.dragBy([10, 300], [500, 400]); // dropped mid-page: still goes to the closest edge
  assert.deepEqual(t.spot(), { edge: 'bottom', pos: 500 - 44 });
  // A pointer that never went down on the notch does nothing.
  t.pill.fire('pointermove', { pointerId: 9, clientX: 10, clientY: 10 });
  assert.deepEqual(t.spot(), { edge: 'bottom', pos: 456 });
});

test('the pill comes back to its saved spot on the same site', async () => {
  const first = await rig();
  first.dragBy([900, 690], [300, 30]);
  const key = siteKey('www.netflix.com');
  assert.equal(key, siteKey('netflix.com'), 'www. is dropped');
  const stored = first.storage.data[key];
  assert.deepEqual(stored, { edge: 'top', at: (256 - 16) / (896 - 16) }, 'saved as an edge and a share along it');
  assert.equal(Object.keys(first.storage.data).length, 1);

  const again = await rig({ saved: first.storage.data });
  assert.deepEqual(again.spot(), first.spot(), 'a new tab on the same site restores the spot');
  const other = await rig({ saved: first.storage.data, host: 'www.youtube.com' });
  assert.deepEqual(other.spot(), HOME, 'another site keeps its own spot (the default)');
  assert.notEqual(siteKey('youtube.com'), key);

  // A spot saved by the old floating pill moves to its nearest edge.
  assert.deepEqual(cleanSpot({ x: 0.9, y: 0.94 }), { edge: 'bottom', at: 0.9 });
  assert.deepEqual(cleanSpot({ x: 0.02, y: 0.5 }), { edge: 'left', at: 0.5 });
  const old = await rig({ saved: { [key]: { x: 0.02, y: 0.5 } } });
  assert.deepEqual(old.spot(), { edge: 'left', pos: 16 + 0.5 * (700 - 88 - 32) });
});

test('the pill stays inside the window after a resize', async () => {
  const t = await rig();
  t.dragBy([900, 680], [1040, 760]); // dropped outside on the right and bottom
  assert.deepEqual(t.spot(), HOME, 'a drop is clamped inside, clear of the corner');
  t.dragBy([980, 300], [995, 650]);
  assert.deepEqual(t.spot(), { edge: 'right', pos: 700 - 88 - 16 }, 'clamped along a side edge too');
  t.win.resize(300, 200);
  assert.deepEqual(t.spot(), { edge: 'right', pos: 200 - 88 - 16 }, 'inside after shrinking');
  // A spot saved in a big window comes back inside a small one.
  const small = await rig({ saved: { [siteKey('netflix.com')]: { edge: 'right', at: 1 } }, size: [320, 240] });
  assert.deepEqual(small.spot(), { edge: 'right', pos: 240 - 88 - 16 });
  // A window too small for the margins still keeps the notch on screen.
  const tiny = await rig({ size: [100, 60] });
  assert.deepEqual(tiny.spot(), { edge: 'bottom', pos: 0 });
  // The default follows a window that has not been customised.
  const fresh = await rig();
  fresh.win.resize(500, 400);
  assert.deepEqual(fresh.spot(), { edge: 'bottom', pos: 500 - 88 - 16 });
});

test('arrow keys move the focused pill and Home resets it', async () => {
  const t = await rig();
  assert.equal(t.pill.getAttribute('tabindex'), '0', 'Tab can focus the pill');
  t.pill.focus();
  assert.equal(t.env.activeElement, t.pill);
  const key = (k, shiftKey = false) => t.pill.fire('keydown', { key: k, shiftKey });
  assert.ok(key('ArrowLeft').defaultPrevented);
  assert.deepEqual(t.spot(), { edge: 'bottom', pos: 886 }, 'slides along the edge');
  key('ArrowLeft', true);
  assert.deepEqual(t.spot(), { edge: 'bottom', pos: 836 }, 'Shift slides further');
  key('ArrowRight');
  assert.deepEqual(t.spot(), { edge: 'bottom', pos: 846 });
  key('ArrowUp');
  assert.deepEqual(t.spot(), { edge: 'top', pos: 846 }, 'an arrow across the edge jumps to the far edge');
  key('ArrowDown');
  assert.deepEqual(t.spot(), { edge: 'bottom', pos: 846 });
  assert.equal(t.storage.sets.length, 5, 'every key move saves');
  const saved = t.storage.data[siteKey('netflix.com')];
  assert.equal(saved.edge, 'bottom');
  assert.ok(Math.abs(16 + saved.at * 880 - 846) < 1e-6);
  const other = key('a');
  assert.ok(!other.defaultPrevented, 'other keys are left alone');
  assert.equal(t.storage.sets.length, 5);
  key('Home');
  assert.deepEqual(t.spot(), HOME, 'Home returns to the default spot');
  assert.equal(t.storage.sets.length, 6);
  for (let i = 0; i < 5; i++) key('ArrowRight', true);
  assert.deepEqual(t.spot(), HOME, 'keys stop short of the corner');
  // On a side edge, up and down slide and left and right jump across.
  t.dragBy([900, 690], [995, 350]);
  key('ArrowDown');
  assert.deepEqual(t.spot(), { edge: 'right', pos: 316 });
  key('ArrowLeft');
  assert.deepEqual(t.spot(), { edge: 'left', pos: 316 });
});

test('a bad saved spot falls back to the corner', async () => {
  const k = siteKey('netflix.com');
  const bad = [undefined, null, 'text', 5, [0.5, 0.5], {}, { x: 0.5 }, { x: -0.1, y: 0.5 }, { x: 0.5, y: 1.2 },
    { x: '0.5', y: '0.5' }, { x: NaN, y: 0.5 }, { x: Infinity, y: 0.5 }, { edge: 'middle', at: 0.5 },
    { edge: 'top' }, { edge: 'top', at: 1.5 }, { edge: 'top', at: '0.5' }, { edge: 'toString', at: 0.5 }];
  for (const value of bad) {
    const t = await rig({ saved: value === undefined ? {} : { [k]: value } });
    assert.deepEqual(t.spot(), HOME, 'default spot for ' + JSON.stringify(value));
  }
  // Storage that throws on read: the pill still shows, in the corner.
  const env = makeEnv();
  const storage = env.makeStorage();
  storage.getError = true;
  const drag = createPillDrag({ window: env.makeWindow(), storage, hostname: 'netflix.com' });
  const countdown = createCountdown({
    document: env.document, pillDrag: drag, hostname: () => 'netflix.com', href: () => 'https://netflix.com/',
    send: () => Promise.resolve(answer(100)), setTimeout: env.ctx.setTimeout, clearTimeout: env.ctx.clearTimeout, visible: () => true,
  });
  countdown.start();
  await flush();
  const host = env.document.getElementById(HOST_ID);
  assert.ok(host, 'the pill shows');
  assert.equal(host.style.left, '896px');
  assert.equal(host.style.bottom, '0px');
  // Storage that throws on write: moving still works and nothing throws.
  storage.setError = true;
  assert.doesNotThrow(() => host.shadow.querySelector('.pill').fire('keydown', { key: 'ArrowLeft' }));
  assert.equal(host.style.left, '886px');
  // No storage at all.
  const none = createPillDrag({ window: env.makeWindow(), storage: null, hostname: 'a.com' });
  assert.deepEqual(none.position(), { edge: 'bottom', at: 1, pos: 0 });
});

test('one drop saves once and is not a click', async () => {
  const t = await rig();
  const base = t.storage.sets.length;
  t.pill.fire('pointerdown', { pointerId: 1, button: 0, clientX: 900, clientY: 680 });
  for (let i = 1; i <= 12; i++) t.pill.fire('pointermove', { pointerId: 1, clientX: 900 - i * 20, clientY: 680 - i * 10 });
  assert.equal(t.storage.sets.length, base, 'nothing saved while moving');
  t.pill.fire('pointerup', { pointerId: 1, clientX: 660, clientY: 560 });
  assert.equal(t.storage.sets.length, base + 1, 'saved once on drop');
  const click = t.pill.fire('click', {});
  assert.ok(click.defaultPrevented && click.stopped, 'the click after a drag is swallowed');
  const next = t.pill.fire('click', {});
  assert.ok(!next.defaultPrevented, 'a later plain click is not swallowed');
  // A press and release without moving is a click and saves nothing.
  t.pill.fire('pointerdown', { pointerId: 2, button: 0, clientX: 700, clientY: 600 });
  t.pill.fire('pointerup', { pointerId: 2, clientX: 700, clientY: 600 });
  assert.equal(t.storage.sets.length, base + 1, 'a tap saves nothing');
  assert.ok(!t.pill.fire('click', {}).defaultPrevented, 'a tap still clicks');
});
