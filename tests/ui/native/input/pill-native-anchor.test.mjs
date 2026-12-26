// The pill never leaves its spot: while it is drawn (at rest) its center is the slot center, and
// the slot itself stays put while the bar opens over it, grows, and shuts again with Esc.
// While the bar is open the pill is not drawn at all (the anchor probe prints null for it).
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { ROOT, centroid, debug, inside, mid, msg, outputLines, place, replay, sleep, snapshot, state, withDebugPill } from '../pill-probe.mjs';

const QUERY = 'What is on my list today?';
const LONG = Array.from({ length: 12 }, (_, i) => `Sentence ${i + 1} of a long reply that makes the card grow taller.`).join(' ');
/**
 * The only animations allowed: the bar's grow and shrink on its own shape (size, place, corner),
 * the late fade of its contents, and a text crossfade inside the card. The pill itself
 * never animates: it has one fixed size.
 */
const ALLOWED = /^(grow-shape:grow-(size|place|corner|show)|[^:]+:grow-contents|card:opacity|card\/\*:contents)$/;
/** The layer named "capsule" is the pill; its one child is the mark (a closed eye and four corner slashes). */
const MARKS = ['mark'];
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
    // The slot is the pill's spot; it never moves, whether or not the pill is drawn right now.
    const spot = mid(s.slot);
    assert.ok(near(spot.x, want.x) && near(spot.y, want.y), `${label}: the slot center ${spot.x}, ${spot.y} left ${want.x}, ${want.y}`);
    // The pill is drawn only at rest: not while the bar is open, grows or shrinks (the panel then holds the bar).
    assert.equal(Boolean(a.capsule), !s.card, `${label}: the pill is drawn exactly while the panel is not holding the bar`);
    for (const [kind, r] of Object.entries(a.capsule ?? {})) {
      const c = mid(r);
      assert.ok(near(c.x, want.x) && near(c.y, want.y), `${label}: the ${kind} pill center ${c.x}, ${c.y} left ${want.x}, ${want.y}`);
      assert.ok(inside(r, a.window), `${label}: the ${kind} pill is clipped by the panel`);
    }
    assert.ok(same(a.window, s.win), `${label}: the panel is at ${a.window}, the app placed it at ${s.win}`);
    assert.deepEqual([...a.inside].sort(), MARKS, `${label}: every mark is a child of the capsule`);
    assert.ok(!(a.capsule && a.card), `${label}: never a pill and a bar at once`);
    if (a.card) assert.ok(s.card, `${label}: the bar's layer is shown only while the panel holds the bar`);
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

test('the pill stays on its spot while the bar opens over it, grows and shuts with Esc, which stops the reply', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    const want = await settle(pill, 'bottom');
    const idle = await watch(pill, want, 'idle');
    const small = idle.last.anchor.window;

    pill.send(state('listening'));
    const listening = await watch(pill, want, 'listening');
    assert.equal(listening.last.state, 'listening');
    assert.ok(!listening.moving.has('capsule:bounds'), 'the pill does not grow or shrink with the voice state');
    const slotSize = listening.last.slot.slice(2);
    assert.deepEqual(slotSize, [55, 55], 'the pill is 55 x 55');
    assert.ok(near(listening.last.anchor.capsule.live[2], slotSize[0]) && near(listening.last.anchor.capsule.live[3], slotSize[1]), `the pill always fills its ${slotSize[0]} x ${slotSize[1]} slot`);
    assert.ok(near(idle.last.anchor.capsule.live[2], slotSize[0]) && near(idle.last.anchor.capsule.live[3], slotSize[1]), 'the same size at rest');

    pill.send(state('thinking', { query: QUERY }));
    const opened = await watch(pill, want, 'card opens');
    assert.ok(opened.last.card, 'the card is open');
    assert.equal(opened.last.side, 'above');
    const tall = opened.last.anchor.window;
    assert.ok(tall[3] > small[3] && tall[1] < small[1], 'the panel grew upward for the card');
    for (const key of ['grow-shape:grow-size', 'grow-shape:grow-place', 'grow-shape:grow-corner']) assert.ok(opened.moving.has(key), `the bar grows out of the pill (${key})`);
    assert.ok(offsets(opened).every((d) => near(d, 0, 0.5)), 'the card itself does not slide: the shape grows under it');

    pill.send(state('speaking', { duration_ms: 9000 }));
    pill.send({ type: 'reply_card', text: LONG, query: QUERY, duration_ms: 9000 });
    const grown = await watch(pill, want, 'card grows');
    assert.equal(grown.last.state, 'speaking');
    assert.ok(grown.last.anchor.window[3] > tall[3], 'the panel grew again for the longer reply');
    assert.ok(!grown.moving.has('grow-shape:grow-size'), 'the grow plays once per opening, not on every resize');
    for (const s of grown.samples) assert.ok(same(s.anchor.card.live, s.anchor.card.model), 'a card that changes height is not slid about');

    const sent = outputLines(pill).filter((l) => l.action).length;
    assert.equal(grown.last.anchor.capsule, null, 'the pill is not drawn while the bar is open');

    // The pill's spot is under the bar, so a click there is no way to stop her; Esc is.
    await debug(pill, { debug: 'key', name: 'cancel' });
    const closed = await watch(pill, want, 'Esc shuts the bar and stops the reply');
    const actions = outputLines(pill).filter((l) => l.action).slice(sent).map((l) => l.action).filter((a) => a === 'stop' || a === 'hush' || a === 'thread_end' || a.startsWith('ptt'));
    assert.deepEqual(actions, ['stop', 'thread_end'], 'Esc stops her and ends the thread; it never hushes or records');
    assert.ok(closed.moving.has('grow-shape:grow-size'), 'the bar shrinks back into the pill');
    assert.equal(closed.last.card, null, 'the bar is gone after the shrink');
    assert.ok(closed.last.anchor.capsule, 'the pill is drawn again once the bar has shrunk');
    assert.equal(closed.last.state, 'stopped');

    pill.send(state('idle'));
    await sleep(400);
    const rest = await watch(pill, want, 'idle again');
    assert.equal(rest.last.state, 'idle');

    // The drawn pixels agree: the pill is painted inside its slot.
    const shot = await snapshot(pill);
    const drawn = centroid(shot, shot.slot, (px) => px[3] > 8);
    assert.ok(drawn.n > 0, 'the pill is drawn inside its slot');
  });
});

test('a bar opened by the top edge stays 16 points inside the screen, covers the pill spot, and the spot does not move', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    const want = await settle(pill, 'top');
    pill.send(state('thinking', { query: QUERY }));
    const opened = await watch(pill, want, 'bar opens by the top edge');
    // The pill sits 20 pt under the top, so there is no room to grow upward: the bar stops 16 pt inside the screen.
    assert.ok(near(opened.last.card[1], opened.last.visible[1] + 16), `the bar's top is 16 pt inside the screen: ${opened.last.card[1]} against ${opened.last.visible[1]}`);
    assert.ok(inside(opened.last.slot, opened.last.card), 'the pill spot lies inside the open bar');
    assert.equal(opened.last.anchor.capsule, null, 'the pill is not drawn while the bar is open');
    assert.ok(opened.moving.has('grow-shape:grow-size'), 'the bar grows out of the pill');
    assert.ok(offsets(opened).every((d) => near(d, 0, 0.5)), 'the card itself does not slide');
    pill.send({ type: 'card_dismiss' });
    const closed = await watch(pill, want, 'card closes');
    assert.equal(closed.last.card, null);
    assert.ok(closed.last.anchor.capsule, 'the pill is drawn again once the bar has shrunk');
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
  assert.match(pill, /CATransaction::setDisableActions\(true\);\s*self\.view\.apply\(look\(p, is_solid\(ctrl\)\), \(slot\.0, slot\.1\)\);/, 'the pill is placed with animations off');
  const draw = source('rest_pill/pill_draw.rs');
  assert.match(draw, /self\.body\.setFrame\(rect\(at\.0, at\.1, PILL_W, PILL_H\)\)/, 'the pill always fills its 55 x 55 slot; it does not grow');
  assert.ok(draw.includes('PillView::new(parent: &CALayer') || draw.includes('pub fn new(parent: &CALayer'), 'the pill is one body layer added to the canvas');
  assert.doesNotMatch(pill + draw, /addSublayer\(&(dash|label|bars)\)/, 'no loose mark is parented to the canvas');
  assert.match(source('rest_pill/grow_layers.rs'), /CABasicAnimation::animationWithKeyPath/, 'the grow is its own explicit animation');
  // A view taken out of the window cross-fades the whole root layer ("root:transition") unless actions are off.
  assert.match(source('footer/type_field.rs'), /setDisableActions\(true\)\);\s*let _: \(\) = msg_send!\[&\*scroll, removeFromSuperview\];\s*CATransaction::commit\(\);/, 'the typing box leaves the window with animations off');
});
