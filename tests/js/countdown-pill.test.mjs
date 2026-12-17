// Contract page-countdown-pill, AC-001 to AC-007: the draggable time-left pill, headless with the fake DOM.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { makeEnv } from './support/fake-dom-recorder.mjs';

const require = createRequire(import.meta.url);
const { HOST_ID, createCountdown } = require('../../src/blocker-extension/countdown/countdown-circle.js');
const { createPillDrag, siteKey } = require('../../src/blocker-extension/countdown/pill-drag.js');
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
  const spot = () => ({ left: parseInt(hostEl.style.left, 10), top: parseInt(hostEl.style.top, 10) });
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
  assert.match(t.hostEl.style.cssText, /width:84px;height:28px/);
  assert.equal(t.hostEl.shadow.querySelector('.time').textContent, '10:00');
  assert.ok(t.hostEl.shadow.children[0].textContent.includes('13px'), 'time text is 13 px');
  const bar = t.hostEl.shadow.querySelector('.bar');
  assert.equal(parseFloat(bar.style.width), 50, 'half the time left is half a bar');
  assert.ok(!t.pill.className.includes('low'));

  const low = await rig({ left: 59, limit: 1200 });
  const lowBar = low.hostEl.shadow.querySelector('.bar');
  assert.equal(low.hostEl.shadow.querySelector('.time').textContent, '0:59');
  assert.ok(parseFloat(lowBar.style.width) < 5 && parseFloat(lowBar.style.width) > 0);
  assert.ok(low.pill.className.includes('low'), 'red under 1:00');
  assert.ok(low.hostEl.shadow.children[0].textContent.includes('.pill.low .bar{background:#e0827d}'));

  const one = await rig({ left: 60, limit: 1200 });
  assert.ok(!one.pill.className.includes('low'), 'exactly 1:00 is not red yet');
  const done = await rig({ left: 0, limit: 1200 });
  assert.equal(parseFloat(done.hostEl.shadow.querySelector('.bar').style.width), 0, 'empty at zero');
});

test('dragging moves the pill and page clicks outside it pass through', async () => {
  const t = await rig();
  assert.deepEqual(t.spot(), { left: 1000 - 84 - 16, top: 700 - 28 - 16 }, 'starts in the bottom-right corner');
  assert.match(t.hostEl.style.cssText, /pointer-events:none/, 'the wrapper never catches page clicks');
  assert.ok(t.hostEl.shadow.children[0].textContent.includes('.pill{') && /pointer-events:auto/.test(t.hostEl.shadow.children[0].textContent));
  assert.deepEqual(Object.keys(t.hostEl.listeners), [], 'no listeners on the wrapper');
  assert.deepEqual(Object.keys(t.env.document.documentElement.listeners), [], 'nothing listens on the page');
  t.dragBy([900, 680], [400, 300]);
  const moved = t.spot();
  assert.deepEqual(moved, { left: 400, top: 276 }, 'the pill follows the pointer');
  assert.ok(t.env.captures.some((c) => c.on) && t.env.captures.some((c) => !c.on), 'uses pointer capture');
  assert.deepEqual(t.spot(), moved, 'it stays where it was dropped');
  // A pointer that never went down on the pill does nothing.
  t.pill.fire('pointermove', { pointerId: 9, clientX: 10, clientY: 10 });
  assert.deepEqual(t.spot(), moved);
});

test('the pill comes back to its saved spot on the same site', async () => {
  const first = await rig();
  first.dragBy([900, 680], [300, 200]);
  const key = siteKey('www.netflix.com');
  assert.equal(key, siteKey('netflix.com'), 'www. is dropped');
  const stored = first.storage.data[key];
  assert.ok(stored && stored.x >= 0 && stored.x <= 1 && stored.y >= 0 && stored.y <= 1, 'saved as fractions');
  assert.equal(Object.keys(first.storage.data).length, 1);

  const again = await rig({ saved: first.storage.data });
  assert.deepEqual(again.spot(), first.spot(), 'a new tab on the same site restores the spot');
  const other = await rig({ saved: first.storage.data, host: 'www.youtube.com' });
  assert.deepEqual(other.spot(), { left: 900, top: 656 }, 'another site keeps its own spot (the corner)');
  assert.notEqual(siteKey('youtube.com'), key);
});

test('the pill stays inside the window after a resize', async () => {
  const t = await rig();
  t.dragBy([900, 680], [1040, 760]); // dropped half outside on the right and bottom
  assert.deepEqual(t.spot(), { left: 1000 - 84, top: 700 - 28 }, 'a drop is clamped inside');
  t.win.resize(300, 200);
  assert.ok(t.spot().left >= 0 && t.spot().left <= 300 - 84, 'inside after shrinking (x)');
  assert.ok(t.spot().top >= 0 && t.spot().top <= 200 - 28, 'inside after shrinking (y)');
  // A spot saved in a big window comes back inside a small one.
  const small = await rig({ saved: { [siteKey('netflix.com')]: { x: 0.99, y: 0.99 } }, size: [320, 240] });
  assert.deepEqual(small.spot(), { left: 320 - 84, top: 240 - 28 });
  // The corner follows a window that has not been customised.
  const fresh = await rig();
  fresh.win.resize(500, 400);
  assert.deepEqual(fresh.spot(), { left: 500 - 84 - 16, top: 400 - 28 - 16 });
});

test('arrow keys move the focused pill and Home resets it', async () => {
  const t = await rig();
  assert.equal(t.pill.getAttribute('tabindex'), '0', 'Tab can focus the pill');
  t.pill.focus();
  assert.equal(t.env.activeElement, t.pill);
  const start = t.spot();
  const key = (k, shiftKey = false) => t.pill.fire('keydown', { key: k, shiftKey });
  assert.ok(key('ArrowLeft').defaultPrevented);
  assert.deepEqual(t.spot(), { left: start.left - 10, top: start.top });
  key('ArrowUp');
  assert.deepEqual(t.spot(), { left: start.left - 10, top: start.top - 10 });
  key('ArrowLeft', true);
  assert.deepEqual(t.spot(), { left: start.left - 60, top: start.top - 10 });
  key('ArrowDown');
  key('ArrowRight');
  assert.deepEqual(t.spot(), { left: start.left - 50, top: start.top });
  assert.equal(t.storage.sets.length, 5, 'every key move saves');
  const saved = t.storage.data[siteKey('netflix.com')];
  assert.ok(Math.abs(saved.x * 1000 - (start.left - 50)) < 1e-6 && Math.abs(saved.y * 700 - start.top) < 1e-6);
  const other = key('a');
  assert.ok(!other.defaultPrevented, 'other keys are left alone');
  assert.equal(t.storage.sets.length, 5);
  key('Home');
  assert.deepEqual(t.spot(), start, 'Home returns to the bottom-right corner');
  assert.equal(t.storage.sets.length, 6);
  for (let i = 0; i < 5; i++) key('ArrowRight', true);
  assert.equal(t.spot().left, 1000 - 84, 'keys stop at the window edge');
});

test('a bad saved spot falls back to the corner', async () => {
  const corner = { left: 900, top: 656 };
  const k = siteKey('netflix.com');
  const bad = [undefined, null, 'text', 5, [0.5, 0.5], {}, { x: 0.5 }, { x: -0.1, y: 0.5 }, { x: 0.5, y: 1.2 },
    { x: '0.5', y: '0.5' }, { x: NaN, y: 0.5 }, { x: Infinity, y: 0.5 }];
  for (const value of bad) {
    const t = await rig({ saved: value === undefined ? {} : { [k]: value } });
    assert.deepEqual(t.spot(), corner, 'corner for ' + JSON.stringify(value));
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
  assert.equal(host.style.left, '900px');
  // Storage that throws on write: moving still works and nothing throws.
  storage.setError = true;
  assert.doesNotThrow(() => host.shadow.querySelector('.pill').fire('keydown', { key: 'ArrowLeft' }));
  assert.equal(host.style.left, '890px');
  // No storage at all.
  const none = createPillDrag({ window: env.makeWindow(), storage: null, hostname: 'a.com' });
  assert.deepEqual(none.position(), { left: 0, top: 0 });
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
