// The pill never leaves its spot: while the reply card opens, grows and closes, and through
// one click that stops the reply, the robot holder's drawn center stays on the slot center.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { ROOT, centroid, debug, inside, mid, msg, outputLines, place, replay, sleep, snapshot, state, withDebugPill } from '../pill-probe.mjs';

const QUERY = 'What is on my list today?';
const LONG = Array.from({ length: 12 }, (_, i) => `Sentence ${i + 1} of a long reply that makes the card grow taller.`).join(' ');
/**
 * The only animations allowed: the antenna cap's glow pulse (an opacity change inside the
 * robot), the card's own entrance and fade (also on the chat's scroll view, which enters
 * with the card), and a text crossfade inside the card. The robot holder itself never
 * animates: it has one fixed slot size.
 */
const ALLOWED = /^(antenna-cap:robot-pulse|(card|NSScrollView):(enter-slide|enter-fade)|card:opacity|card\/\*:contents)$/;
/** The holder named "capsule" holds the one drawn robot. */
const MARKS = ['robot'];
const RISE = 32;
const near = (a, b, eps = 0.01) => Math.abs(a - b) <= eps;
const same = (a, b) => a.length === b.length && a.every((v, i) => near(v, b[i]));
/** A light sample: where things really are on screen, with no bitmap written. */
const look = (pill) => debug(pill, { debug: 'snapshot' });
const source = (name) => readFileSync(resolve(ROOT, 'ui/src/native', name), 'utf8');

/**
 * Samples the pill for half a second after a step. In every sample the capsule, both
 * where it rests ("model") and where it is drawn right now ("live"), must be centered
 * on `want`, inside the panel, and hold all its marks. Returns the samples and every
 * animation seen.
 */
async function watch(pill, want, label) {
  const started = Date.now();
  const samples = [];
  const moving = new Set();
  while (Date.now() - started < 520) {
    const s = await look(pill);
    const a = s.anchor;
    for (const [kind, r] of Object.entries(a.capsule)) {
      const c = mid(r);
      assert.ok(near(c.x, want.x) && near(c.y, want.y), `${label}: the ${kind} pill center ${c.x}, ${c.y} left ${want.x}, ${want.y}`);
      assert.ok(inside(r, a.window), `${label}: the ${kind} pill is clipped by the panel`);
    }
    assert.ok(same(a.window, s.win), `${label}: the panel is at ${a.window}, the app placed it at ${s.win}`);
    assert.deepEqual([...a.inside].sort(), MARKS, `${label}: every mark is a child of the capsule`);
    assert.equal(Boolean(a.card), Boolean(s.card), `${label}: the card layer is shown exactly while a card is open`);
    if (a.card) assert.ok(inside(a.card.live, a.window), `${label}: the card is clipped by the panel`);
    a.moving.forEach((m) => moving.add(m));
    samples.push(s);
    await sleep(15);
  }
  const stray = [...moving].filter((m) => !ALLOWED.test(m));
  assert.deepEqual(stray, [], `${label}: only the pill size and the card entrance may animate`);
  return { samples, moving, first: samples[0], last: samples.at(-1) };
}

/** How far the drawn card is from its resting place in each sample (positive is lower). */
const offsets = (seen) => seen.samples.filter((s) => s.anchor.card).map((s) => s.anchor.card.live[1] - s.anchor.card.model[1]);

async function settle(pill, where) {
  const want = mid(await place(pill, where));
  await sleep(400);
  await look(pill);
  return want;
}

test('the pill stays on its spot while the card opens, grows and closes, and through a hold that stops and listens', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    const want = await settle(pill, 'bottom');
    const idle = await watch(pill, want, 'idle');
    const small = idle.last.anchor.window;

    pill.send(state('listening'));
    const listening = await watch(pill, want, 'listening');
    assert.equal(listening.last.state, 'listening');
    assert.ok(!listening.moving.has('capsule:bounds'), 'the robot does not grow or shrink with the voice state');
    const slotSize = listening.last.slot.slice(2);
    assert.ok(near(listening.last.anchor.capsule.live[2], slotSize[0]) && near(listening.last.anchor.capsule.live[3], slotSize[1]), `the robot holder always fills its ${slotSize[0]} x ${slotSize[1]} slot`);
    assert.ok(near(idle.last.anchor.capsule.live[2], slotSize[0]) && near(idle.last.anchor.capsule.live[3], slotSize[1]), 'the same size at rest');

    pill.send(state('thinking', { query: QUERY }));
    const opened = await watch(pill, want, 'card opens');
    assert.ok(opened.last.card, 'the card is open');
    assert.equal(opened.last.side, 'above');
    const tall = opened.last.anchor.window;
    assert.ok(tall[3] > small[3] && tall[1] < small[1], 'the panel grew upward for the card');
    for (const key of ['card:enter-slide', 'card:enter-fade']) assert.ok(opened.moving.has(key), `the card entrance plays (${key})`);
    const rise = offsets(opened);
    assert.ok(rise.every((d) => d >= -0.01 && d <= RISE + 0.01), `the card only rises into place, from the pill's side: ${rise}`);
    assert.ok(Math.max(...rise) > 0.5, `the card is seen sliding up: ${rise}`);
    assert.ok(near(rise.at(-1), 0, 0.5), 'and it ends exactly in place');

    pill.send(state('speaking', { duration_ms: 9000 }));
    pill.send({ type: 'reply_card', text: LONG, query: QUERY, duration_ms: 9000 });
    const grown = await watch(pill, want, 'card grows');
    assert.equal(grown.last.state, 'speaking');
    assert.ok(grown.last.anchor.window[3] > tall[3], 'the panel grew again for the longer reply');
    assert.ok(!grown.moving.has('card:enter-slide'), 'the entrance plays once per card, not on every resize');
    for (const s of grown.samples) assert.ok(same(s.anchor.card.live, s.anchor.card.model), 'a card that changes height is not slid about');

    const sent = outputLines(pill).filter((l) => l.action).length;
    await debug(pill, { debug: 'mouse', kind: 'down', ...want });
    const pressed = await watch(pill, want, 'a press on the pill changes nothing yet');
    const quiet = outputLines(pill).filter((l) => l.action).slice(sent).map((l) => l.action).filter((a) => a === 'stop' || a === 'hush' || a === 'thread_end' || a.startsWith('ptt'));
    assert.deepEqual(quiet, [], 'the press alone sends nothing: no hush and no recording');
    assert.equal(pressed.last.state, 'speaking');
    assert.ok(pressed.last.card, 'the card stays on the press');
    for (const s of pressed.samples) assert.ok(same(s.anchor.window, grown.last.anchor.window) && s.card, 'the panel keeps its size while the button is down');

    await debug(pill, { debug: 'mouse', kind: 'up', ...want });
    const closed = await watch(pill, want, 'the release is a click that stops the reply and closes the card');
    const actions = outputLines(pill).filter((l) => l.action).slice(sent).map((l) => l.action).filter((a) => a === 'stop' || a === 'hush' || a === 'thread_end' || a.startsWith('ptt'));
    assert.deepEqual(actions, ['stop', 'thread_end'], 'the click stops her and ends the thread; it never hushes or records');
    assert.equal(closed.last.card, null, 'the card is gone after the click');
    assert.equal(closed.last.state, 'stopped');

    pill.send(state('idle'));
    await sleep(400);
    const rest = await watch(pill, want, 'idle again');
    assert.equal(rest.last.state, 'idle');

    // The drawn pixels agree: the robot is painted inside its slot.
    const shot = await snapshot(pill);
    const robot = centroid(shot, shot.slot, (px) => px[3] > 8);
    assert.ok(robot.n > 0, 'the robot is drawn inside its slot');
  });
});

test('a card below the pill slides in from the pill side and the pill still does not move', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    const want = await settle(pill, 'top');
    pill.send(state('thinking', { query: QUERY }));
    const opened = await watch(pill, want, 'card opens below');
    assert.equal(opened.last.side, 'below');
    const drop = offsets(opened);
    assert.ok(drop.every((d) => d <= 0.01 && d >= -RISE - 0.01), `the card only drops into place: ${drop}`);
    assert.ok(Math.min(...drop) < -0.5 && near(drop.at(-1), 0, 0.5), `the card is seen sliding down and lands in place: ${drop}`);
    pill.send({ type: 'card_dismiss' });
    const closed = await watch(pill, want, 'card closes');
    assert.equal(closed.last.card, null);
  });
});

test('late messages from a stopped turn cannot end a new hotkey hold or reopen the card; a mouse click ignores them too', () => {
  const card = { type: 'reply_card', text: 'An old reply that was stopped.', query: QUERY };
  const run = (down, up) => replay([
    msg(0, state('thinking', { query: QUERY })), msg(100, state('speaking')), msg(150, card),
    { t: 1000, op: down }, { t: 1080, op: up },
    { t: 1300, op: down },
    msg(1350, state('thinking', { query: QUERY })), msg(1400, card), msg(1450, state('speaking')),
    { t: 2100, op: up },
    msg(2600, state('thinking', { query: 'A new question' })),
  ]);
  const mouse = run('down', 'up');
  assert.deepEqual([mouse[3].state, mouse[3].posts], ['speaking', []], 'a mouse press alone changes nothing');
  assert.deepEqual([mouse[4].state, mouse[4].posts, mouse[4].card.active], ['stopped', ['card_dismiss', 'stop', 'thread_end'], false], 'the click stops, ends the thread and closes the card');
  for (const late of mouse.slice(6, 9)) assert.equal(late.state, 'stopped', 'a late message from the old turn does not wake the pill during the flash');
  assert.deepEqual([mouse[9].posts, mouse[9].card.active], [[], true], 'a second click opens an empty card and posts nothing');
  assert.deepEqual([mouse[10].state, mouse[10].card.visible], ['thinking', true], 'the new turn then shows its own card');
  const out = run('hotkey_down', 'hotkey_up');
  assert.deepEqual([out[3].state, out[3].posts, out[3].card.visible], ['held', ['hush', 'ptt_start'], true], 'the press hushes the reply, keeps the card and listens');
  assert.deepEqual([out[4].state, out[4].posts.filter((a) => a !== 'card_dismiss'), out[4].card.active], ['stopped', ['ptt_cancel', 'thread_end'], false], 'a quick release stops, ends the thread and closes the card');
  assert.deepEqual([out[5].state, out[5].posts], ['held', ['ptt_start']], 'a press during the stopped flash starts a new hold');
  for (const late of out.slice(6, 9)) {
    assert.deepEqual([late.state, late.hold, late.card.active, late.posts.filter((a) => a !== 'card_dismiss')], ['held', true, false, []], 'a late message from the old turn changes nothing');
    assert.deepEqual(late.size, out[5].size, 'and the pill keeps its size');
  }
  assert.deepEqual(out[9].posts, ['ptt_end'], 'the release still ends the new hold');
  assert.deepEqual([out[10].state, out[10].card.visible], ['thinking', true], 'the new turn then opens its own card');
});

test('the window frame, the pill anchor and the card are applied in one step with implicit animations off', () => {
  const app = source('app.rs');
  const step = app.slice(app.indexOf('self.panel.begin_layout()'), app.indexOf('self.panel.end_layout(moved)'));
  for (const call of ['self.panel.set_frame(win', 'self.pill.render(', 'self.card.render(', 'self.card.clear()']) {
    assert.ok(step.includes(call), `${call} runs inside the layout step`);
  }
  const panel = source('panel.rs');
  assert.match(panel, /pub fn begin_layout\(&self\) \{\s*CATransaction::begin\(\);\s*CATransaction::setDisableActions\(true\);/);
  assert.match(panel, /pub fn end_layout\(&self, moved: bool\) \{\s*CATransaction::commit\(\);\s*if moved \{ CATransaction::flush\(\); \}/);
  assert.match(panel, /pub fn set_frame[^}]*setDisableActions\(true\);[^}]*setFrame_display[^}]*self\.root\.setFrame\(size\);\s*self\.canvas\.setFrame\(size\);/);
  const pill = source('pill_layers.rs');
  assert.match(pill, /CATransaction::setDisableActions\(true\);\s*self\.robot\.root\(\)\.setBounds\(rect\(0\.0, 0\.0, slot\.2, slot\.3\)\);\s*self\.robot\.root\(\)\.setPosition\(CGPoint::new\(cx, cy\)\);/, 'the robot center is set with animations off');
  assert.match(pill, /self\.robot\.root\(\)\.setBounds\(rect\(0\.0, 0\.0, slot\.2, slot\.3\)\)/, 'the robot always fills its slot; it does not grow');
  assert.doesNotMatch(pill, /robot\.root\(\)\.setFrame/, 'the robot position never rides along with a size animation');
  assert.ok(pill.includes('root.addSublayer(robot.root())'), 'the robot holder is the one child of the canvas');
  assert.doesNotMatch(pill, /root\.addSublayer\(&(dash|label)\)/, 'no loose mark is parented to the canvas');
  assert.match(source('card_layers.rs'), /if entering \{ slide_in\(&self\.card,/, 'the card entrance is its own explicit animation');
});
