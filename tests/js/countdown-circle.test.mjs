// Contract page-countdown-circle, AC-003 to AC-007: the time-left circle, headless with the fake DOM.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { makeEnv, readExt } from './support/fake-dom-recorder.mjs';

const require = createRequire(import.meta.url);
const circle = require('../../src/blocker-extension/countdown/countdown-circle.js');
const { HOST_ID, formatTime, cleanReply, nextState, mergeReply, createCountdown } = circle;
const flush = () => new Promise((resolve) => setImmediate(resolve));
const answer = (left, limit = 1800) => ({ domain: 'netflix.com', seconds_left: left, limit_seconds: limit });

function rig(reply, { visible = true, href = 'https://www.netflix.com/browse' } = {}) {
  const env = makeEnv();
  const page = { visible, href, reply };
  const sent = [];
  const send = (message) => {
    sent.push(message);
    if (message.type !== 'LEKO_TIME_LEFT') return Promise.resolve({ ok: true });
    return page.reply instanceof Error ? Promise.reject(page.reply) : Promise.resolve(page.reply);
  };
  const make = () => createCountdown({
    document: env.document, send, setTimeout: env.ctx.setTimeout, clearTimeout: env.ctx.clearTimeout,
    hostname: () => new URL(page.href).hostname, href: () => page.href, visible: () => page.visible,
  });
  const hosts = () => { const out = []; env.document.documentElement.walk((n) => { if (n.id === HOST_ID) out.push(n); }); return out; };
  const text = () => { const host = hosts()[0]; return host ? host.shadow.querySelector('.time').textContent : null; };
  const asks = (type) => sent.filter((m) => m.type === type);
  const run = async (ms) => { for (let i = 0; i < ms / 1000; i++) { env.advance(1000); await flush(); } };
  return { env, page, sent, make, hosts, text, asks, run };
}

// The look of the notch: where the host sits, its style sheet and the three parts inside the pill.
function assertNotchLook(host) {
  assert.match(host.style.cssText, /position:fixed/);
  assert.match(host.style.cssText, /right:16px;bottom:0/, 'without a drag controller the notch sits on the bottom edge');
  assert.equal(host.getAttribute('data-edge'), 'bottom');
  assert.match(host.style.cssText, /pointer-events:none/);
  assert.match(host.style.cssText, /z-index:2147483647/);
  assert.match(host.style.cssText, /width:88px;height:64px/, '64 px square notch plus a 12 px shoulder each side');
  const css = host.shadow.children[0].textContent;
  for (const piece of ['#151515', 'drop-shadow(0 0 .6px rgba(255,255,255,.75))', '#98af91', 'tabular-nums', '600 13px', '#fff',
    'gap:4px', '.brand{', 'font:11px/1', 'font-weight:700', 'letter-spacing:.14em', '.rule{width:40px;height:1px',
    ':host([data-edge=bottom]) .pill{left:12px;bottom:0;width:64px;height:64px;border-radius:12px 12px 0 0}',
    ':host([data-edge=top]) .pill{left:12px;top:0;width:64px;height:64px;border-radius:0 0 12px 12px}',
    ':host([data-edge=right]) .pill{right:0;top:12px;width:64px;height:64px;border-radius:12px 0 0 12px}',
    ':host([data-edge=left]) .pill{left:0;top:12px;width:64px;height:64px;border-radius:0 12px 12px 0}',
    'radial-gradient(circle at 0 0,transparent 11.5px,#151515 12px)']) {
    assert.ok(css.includes(piece), piece);
  }
  for (const turned of ['writing-mode', 'rotate(', '-webkit-writing-mode']) {
    assert.ok(!css.includes(turned), 'the stack stays upright on every edge: no ' + turned);
  }
  for (const gone of ['.bar', '.track', '#e0827d', '.low']) assert.ok(!css.includes(gone), 'no ' + gone);
  for (const edge of ['top', 'bottom', 'left', 'right']) {
    assert.ok(css.includes(':host([data-edge=' + edge + ']) .pill::before{') && css.includes(':host([data-edge=' + edge + ']) .pill::after{'),
      edge + ' has both shoulders');
  }
  const pill = host.shadow.querySelector('.pill');
  assert.equal(pill.children.length, 3, 'the brand, the rule and the time sit inside the notch');
  assert.deepEqual(pill.children.map((c) => c.className), ['brand', 'rule', 'time'], 'in that order');
  assert.equal(pill.children[0].textContent, 'LEKO', 'the mark is spelled LEKO');
  assert.equal(pill.children[0].getAttribute('aria-hidden'), 'true');
  assert.equal(pill.children[1].getAttribute('aria-hidden'), 'true');
  assert.equal(pill.children[2].textContent, '0:07');
  assert.equal(pill.className, 'pill', 'no colour change under a minute');
  return pill;
}

test('the circle shows minutes and seconds and empties as time runs out', async () => {
  assert.equal(formatTime(42), '0:42');
  assert.equal(formatTime(725), '12:05');
  assert.equal(formatTime(5), '0:05', 'seconds keep their leading zero');
  assert.equal(formatTime(0), '0:00');
  assert.equal(formatTime(60), '1:00');
  assert.equal(formatTime(5999), '99:59', '99 min 59 s is the last minute-second reading');
  assert.equal(formatTime(6000), '1.7h', '100 min becomes hours to one decimal');
  assert.equal(formatTime(9000), '2.5h');
  assert.equal(formatTime(7200), '2.0h');
  assert.equal(formatTime(86400), '24.0h');
  assert.equal(circle.barShare, undefined, 'the notch has no bar');

  const t = rig(answer(7));
  const countdown = t.make();
  countdown.start();
  await flush();
  assert.equal(t.text(), '0:07');
  assert.equal(t.hosts().length, 1);
  const pill = assertNotchLook(t.hosts()[0]);
  await t.run(3000);
  assert.equal(t.text(), '0:04');
  await t.run(4000);
  assert.equal(t.text(), '0:00');
  assert.equal(pill.className, 'pill');

  const long = rig(answer(1500));
  long.make().start();
  await flush();
  assert.equal(long.text(), '25:00');
  const hours = rig(answer(9000));
  hours.make().start();
  await flush();
  assert.equal(hours.text(), '2.5h', 'over 99 minutes shows hours in the notch');
});

test('the circle counts only while the tab is visible and re-syncs with the daemon', async () => {
  assert.deepEqual(nextState({ left: 10, limit: 20 }, true), { left: 9, limit: 20 });
  assert.deepEqual(nextState({ left: 10, limit: 20 }, false), { left: 10, limit: 20 });
  assert.deepEqual(nextState({ left: 0, limit: 20 }, true), { left: 0, limit: 20 });

  const t = rig(answer(100));
  t.make().start();
  await flush();
  assert.equal(t.text(), '1:40');
  await t.run(3000);
  assert.equal(t.text(), '1:37', 'one second per second while visible');
  t.page.visible = false;
  await t.run(5000);
  assert.equal(t.text(), '1:37', 'nothing counts in a hidden tab');
  assert.equal(t.asks('LEKO_TIME_LEFT').length, 1, 'a hidden tab does not ask the daemon either');
  t.page.visible = true;
  t.page.reply = answer(50);
  await t.run(6000);
  assert.equal(t.asks('LEKO_TIME_LEFT').length, 1, 'ten visible seconds have not passed yet');
  await t.run(1000);
  assert.equal(t.asks('LEKO_TIME_LEFT').length, 2, 'ten visible seconds after the first ask it asks again');
  assert.equal(t.text(), '0:50', 'the daemon number replaces the local one');
  assert.deepEqual(t.asks('LEKO_TIME_LEFT')[1], { type: 'LEKO_TIME_LEFT', domain: 'www.netflix.com' });
  await t.run(10000);
  assert.equal(t.asks('LEKO_TIME_LEFT').length, 3, 'and again every 10 s');
});

test('a check on the same page never makes the time jump back up', async () => {
  const s = { left: 50, limit: 60 };
  assert.equal(mergeReply(s, { left: 60, limit: 60 }, false), s, 'an old saved count is ignored');
  assert.deepEqual(mergeReply(s, { left: 45, limit: 60 }, false), { left: 45, limit: 60 }, 'a lower count is taken');
  assert.deepEqual(mergeReply(s, { left: 60, limit: 60 }, true), { left: 60, limit: 60 }, 'a fresh look takes it as it is');
  assert.deepEqual(mergeReply(s, { left: 120, limit: 120 }, false), { left: 120, limit: 120 }, 'a new limit is taken');
  assert.equal(mergeReply(s, null, false), null);

  const t = rig(answer(60, 60));
  t.make().start();
  await flush();
  assert.equal(t.text(), '1:00');
  await t.run(10000);
  assert.equal(t.asks('LEKO_TIME_LEFT').length, 2);
  assert.equal(t.text(), '0:50', 'the daemon still says 60, the notch keeps 0:50');
  await t.run(1000);
  assert.equal(t.text(), '0:49');
  t.page.href = 'https://www.netflix.com/watch/1';
  await t.run(1000);
  assert.equal(t.text(), '1:00', 'an in-page move takes the daemon number as it is');
});

test('at zero the tab asks for the block page', async () => {
  const t = rig(answer(2));
  t.make().start();
  await flush();
  assert.equal(t.asks('LEKO_TIME_UP').length, 0, 'not before zero');
  await t.run(1000);
  assert.equal(t.text(), '0:01');
  assert.equal(t.asks('LEKO_TIME_UP').length, 0);
  await t.run(1000);
  assert.equal(t.text(), '0:00');
  assert.equal(t.asks('LEKO_TIME_UP').length, 1, 'the worker is asked to move this tab');
  assert.deepEqual(t.asks('LEKO_TIME_UP')[0], { type: 'LEKO_TIME_UP' });
  await t.run(3000);
  assert.equal(t.asks('LEKO_TIME_UP').length, 1, 'asked once, not every second');
  // Usage already over the limit when the page opens: zero from the first answer.
  const spent = rig(answer(0));
  spent.make().start();
  await flush();
  assert.equal(spent.text(), '0:00');
  assert.equal(spent.asks('LEKO_TIME_UP').length, 1);
  // The page never asks the daemon itself: only the worker is messaged.
  assert.ok(!readExt('countdown/countdown-circle.js').includes('fetch('), 'no direct daemon fetch from a page');
  const manifest = JSON.parse(readExt('manifest.json'));
  const entry = manifest.content_scripts.find((c) => c.js.includes('countdown/countdown-circle.js'));
  assert.ok(entry, 'the content script is in the manifest');
  assert.deepEqual(entry.matches, ['http://*/*', 'https://*/*']);
  assert.equal(entry.all_frames, false);
  const worker = readExt('background.js');
  assert.ok(worker.includes('LEKO_TIME_UP') && worker.includes('ui/blocked.html') && worker.includes('/api/time-left'));
  assert.ok(worker.split('\n').length <= 350, 'background.js stays within the 350 line cap');
});

test('no answer or a bad answer hides the circle', async () => {
  assert.equal(cleanReply(null), null);
  assert.equal(cleanReply({ limit: null }), null);
  assert.equal(cleanReply(answer(-1)), null);
  assert.equal(cleanReply(answer('12')), null);
  assert.equal(cleanReply(answer(NaN)), null);
  assert.equal(cleanReply(answer(Infinity)), null);
  assert.equal(cleanReply(answer(5, 0)), null);
  assert.deepEqual(cleanReply(answer(5.9, 60)), { left: 5, limit: 60 });
  const bad = [undefined, null, 'text', 42, {}, { limit: null }, answer(-3), answer('9'), answer(NaN), answer(5, -1),
    { seconds_left: 5 }, new Error('daemon down')];
  for (const reply of bad) {
    const t = rig(reply);
    t.make().start();
    await flush();
    await t.run(2000);
    assert.equal(t.hosts().length, 0, 'no circle for ' + String(reply && reply.message ? reply.message : JSON.stringify(reply)));
    const dump = t.env.created.map((n) => n.textContent).join('');
    assert.ok(!dump.includes('NaN'), 'never NaN on screen');
    assert.equal(t.asks('LEKO_TIME_UP').length, 0, 'a bad answer never moves the tab');
  }
  // A circle already showing goes away when the next answer is bad, and returns with a good one.
  const t = rig(answer(100));
  t.make().start();
  await flush();
  assert.equal(t.hosts().length, 1);
  t.page.reply = new Error('daemon stopped');
  await t.run(10000);
  assert.equal(t.hosts().length, 0, 'a stuck circle is removed');
  t.page.reply = answer(30);
  await t.run(30000);
  assert.equal(t.hosts().length, 1);
});

test('a reload or in-page move keeps one circle', async () => {
  const t = rig(answer(300));
  const countdown = t.make();
  countdown.start();
  await flush();
  assert.equal(t.hosts().length, 1);
  const before = t.hosts()[0];
  // Netflix-style move: the address changes without a page load.
  t.page.href = 'https://www.netflix.com/watch/81234567';
  t.page.reply = answer(250);
  await t.run(1000);
  assert.equal(t.hosts().length, 1, 'one circle after the move');
  assert.equal(t.hosts()[0], before, 'the same host element is reused');
  assert.equal(t.text(), '4:10', 'and it shows the fresh answer');
  t.page.href = 'https://www.netflix.com/title/70143836';
  await t.run(1000);
  assert.equal(t.hosts().length, 1);
  // Moving to a site without a limit takes the circle away; coming back brings back exactly one.
  t.page.href = 'https://help.example.org/';
  t.page.reply = { domain: 'help.example.org', limit: null };
  await t.run(1000);
  assert.equal(t.hosts().length, 0);
  t.page.href = 'https://www.netflix.com/browse';
  t.page.reply = answer(200);
  await t.run(1000);
  assert.equal(t.hosts().length, 1);
  // A second injection of the script (extension reload) replaces the old host, never stacks one.
  const second = t.make();
  second.start();
  await flush();
  assert.equal(t.hosts().length, 1);
  assert.equal(t.text(), '3:20');
});

test('the page script starts itself once, in the top frame only', async () => {
  const boot = (top) => {
    const t = rig(answer(90));
    const ctx = t.env.ctx;
    const messages = [];
    ctx.chrome.runtime.sendMessage = (message, done) => { messages.push(message); done(message.type === 'LEKO_TIME_LEFT' ? answer(90) : { ok: true }); };
    ctx.document.visibilityState = 'visible';
    ctx.document.addEventListener = () => {};
    ctx.location = { hostname: 'www.netflix.com', href: 'https://www.netflix.com/browse' };
    t.env.vmGet(top ? 'this.top = globalThis' : 'this.top = {}');
    t.env.load('countdown/countdown-circle.js');
    t.env.load('countdown/countdown-circle.js');
    return { t, messages };
  };
  const top = boot(true);
  await flush();
  assert.equal(top.messages.length, 1, 'a second load does not start a second loop');
  assert.equal(top.t.hosts().length, 1);
  assert.equal(top.t.text(), '1:30');
  const frame = boot(false);
  await flush();
  assert.equal(frame.messages.length, 0, 'a frame inside a page gets no circle');
  assert.equal(frame.t.hosts().length, 0);
});
