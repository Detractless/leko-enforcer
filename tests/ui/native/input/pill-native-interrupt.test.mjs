// One hold interrupts and talks: a press while she thinks or speaks stops that turn and
// listens in the same hold; a quick tap only stops. And the pointer becomes a hand over the
// pill and over the card's close X, and nowhere else.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { ROOT, corner, debug, mid, msg, place, replay, sleep, snapshot, state, withDebugPill } from '../pill-probe.mjs';

const QUERY = 'What is on my list today?';
const REPLY = { type: 'reply_card', text: 'An old reply that is still being spoken.', query: QUERY, duration_ms: 9000 };
const source = (name) => readFileSync(resolve(ROOT, 'ui/src/native', name), 'utf8');
const posts = (out) => out.flatMap((r) => r.posts);
/** What leko-voice sends back for `stop` and then `ptt_start`. */
const echoes = (t) => [msg(t, { type: 'card_dismiss' }), msg(t + 1, { type: 'reset' }), msg(t + 2, state('idle')), msg(t + 3, state('listening'))];
const PATHS = [['down', 'up', 'mouse'], ['hotkey_down', 'hotkey_up', 'hotkey']];

test('one hold while she thinks or speaks stops her and records the new request in the same press', () => {
  for (const busy of ['thinking', 'speaking']) {
    for (const [down, up, name] of PATHS) {
      const what = `${busy}, ${name}`;
      const out = replay([
        msg(0, state(busy, { query: QUERY })),
        { t: 1000, op: down }, ...echoes(1010),
        { t: 1900, op: up },
        msg(2600, state('thinking', { query: 'A new question' })), msg(3400, state('speaking')), msg(6000, state('idle')),
      ]);
      const press = out[1];
      assert.deepEqual(press.posts.slice(-2), ['stop', 'ptt_start'], `${what}: stop goes out first, then the new turn, in the same press`);
      assert.deepEqual([press.state, press.hold, press.card.visible], ['held', true, false], `${what}: the pill shows the hold at once and the card is gone`);
      for (const echo of out.slice(2, 6)) {
        assert.deepEqual([echo.hold, echo.posts, echo.card.visible], [true, [], false], `${what}: the answers to stop and ptt_start do not end the hold`);
        assert.ok(['held', 'listening'].includes(echo.state), `${what}: still held or listening, got ${echo.state}`);
      }
      assert.deepEqual([out[6].posts, out[6].state, out[6].hold], [['ptt_end'], 'listening', false], `${what}: the release hands over the recording`);
      assert.deepEqual([out[7].state, out[7].card.visible], ['thinking', true], `${what}: the new turn opens its own card`);
      assert.equal(out[8].state, 'speaking', `${what}: and its reply is spoken`);
      assert.deepEqual([out[9].state, out[9].hold], ['idle', false], `${what}: idle at the end`);
      const sent = posts(out).filter((a) => a === 'stop' || a.startsWith('ptt'));
      assert.deepEqual(sent, ['stop', 'ptt_start', 'ptt_end'], `${what}: one stop, one recording, no second press`);
    }
  }
});

test('a quick tap while she thinks or speaks only stops, up to 200 ms', () => {
  for (const busy of ['thinking', 'speaking']) {
    for (const [down, up, name] of PATHS) {
      const what = `${busy}, ${name}`;
      const out = replay([
        msg(0, state(busy, { query: QUERY })),
        { t: 1000, op: down }, { t: 1150, op: up },
        ...echoes(1160), msg(1170, { type: 'card_dismiss' }), msg(1171, state('idle')),
        { t: 2300, op: 'query' }, { t: 2400, op: 'query' },
      ]);
      assert.deepEqual(out[1].posts.slice(-2), ['stop', 'ptt_start'], `${what}: the press stops her`);
      assert.deepEqual([out[2].posts, out[2].state, out[2].hold], [['ptt_cancel'], 'stopped', false], `${what}: the quick release throws the recording away`);
      for (const echo of out.slice(3, 9)) assert.deepEqual([echo.state, echo.posts, echo.hold], ['stopped', [], false], `${what}: the stopped look stays for its 1.2 s`);
      assert.equal(out[9].state, 'stopped', `${what}: still stopped 1.15 s after the release`);
      assert.deepEqual([out[10].state, out[10].next_wake], ['idle', null], `${what}: then idle with nothing left to run`);
      assert.ok(!posts(out).includes('ptt_end'), `${what}: a tap never starts a turn`);
    }
  }
  const edge = (ms) => replay([msg(0, state('speaking')), { t: 1000, op: 'down' }, { t: 1000 + ms, op: 'up' }])[2];
  assert.deepEqual([edge(200).posts, edge(200).state], [['ptt_cancel'], 'stopped'], '200 ms is still a tap');
  assert.deepEqual([edge(201).posts, edge(201).state], [['ptt_end'], 'listening'], '201 ms is a hold');
});

test('the hold that interrupts keeps the reply card, hushes her and ignores late messages from the old turn', () => {
  const out = replay([
    msg(0, state('thinking', { query: QUERY })), msg(100, state('speaking', { duration_ms: 9000 })), msg(150, REPLY),
    { t: 1000, op: 'down' },
    msg(1040, state('thinking', { query: QUERY })), msg(1080, REPLY), msg(1120, state('speaking')), msg(1160, state('stopped')),
    { t: 1800, op: 'up' },
  ]);
  assert.equal(out[2].card.visible, true, 'the reply card is open before the press');
  assert.deepEqual(out[3].posts, ['hush', 'ptt_start']);
  assert.equal(out[3].card.visible, true, 'the thread stays on screen');
  for (const late of out.slice(4, 8)) {
    assert.deepEqual([late.state, late.hold, late.card.visible, late.posts], ['held', true, true, []], 'a late message from the hushed turn changes nothing');
  }
  assert.deepEqual(out[8].posts, ['ptt_end'], 'the release still ends the new recording');
});

test('an interrupting hold can never get stuck: lost mouse-up, lost focus and the 5 minute cap all end it', () => {
  const lost = replay([msg(0, state('speaking')), { t: 1000, op: 'down' }, { t: 2000, op: 'lost_up' }, { t: 2500, op: 'query' }, msg(2600, state('idle'))]);
  assert.deepEqual([lost[2].state, lost[2].hold], ['held', true], 'no mouse-up arrived');
  assert.deepEqual([lost[3].posts, lost[3].hold], [['ptt_end'], false], 'the button watchdog ends the hold within 500 ms');
  assert.equal(lost[4].state, 'idle');

  const blur = replay([msg(0, state('thinking')), { t: 1000, op: 'down' }, { t: 1600, op: 'blur' }]);
  assert.deepEqual([blur[2].posts, blur[2].hold], [['ptt_end'], false], 'losing focus ends the hold');

  const capped = replay([msg(0, state('speaking')), { t: 1000, op: 'down' }, { t: 300_900, op: 'query' }, { t: 301_100, op: 'query' }]);
  assert.deepEqual([capped[2].state, capped[2].hold], ['held', true]);
  assert.deepEqual([capped[3].posts, capped[3].hold], [['ptt_end'], false], 'the 5 minute cap ends the hold');

  // The close X still only stops: it never starts a recording.
  const close = replay([msg(0, state('speaking')), msg(10, REPLY), { t: 500, op: 'close' }, { t: 1800, op: 'query' }]);
  assert.deepEqual([close[2].state, close[2].posts.filter((a) => a === 'stop' || a === 'thread_end' || a.startsWith('ptt'))], ['stopped', ['stop', 'thread_end']]);
  assert.equal(close[3].state, 'idle');

  const ctrl = source('controller.rs');
  assert.ok(!ctrl.includes('stop_press'), 'the old "press only stops" switch is gone');
  const plans = source('thread/hold_rule.rs');
  assert.ok(plans.includes('posts: &["stop", "ptt_start"]'), 'stop is planned before ptt_start');
  assert.match(ctrl.slice(ctrl.indexOf('pub fn pointer_down')), /hold_plan/, 'the press follows the hold plan');
});

test('the pointer is a hand over the pill and the close X, and an arrow everywhere else', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    for (const where of ['top', 'bottom']) {
      await place(pill, where);
      pill.send(state('speaking', { duration_ms: 9000 }));
      pill.send(REPLY);
      await sleep(500);
      const s = await snapshot(pill);
      assert.ok(s.card, `${where}: the card is open`);
      assert.equal(s.hand, false, `${where}: no hand before the pointer arrives`);
      const cap = mid(s.capsule);
      const spots = [
        ['the pill', cap, true, false],
        ['the card body', mid(s.card), false, false],
        ['the model button', corner(s).modelPt, true, false],
        ['the X', corner(s).closePt, true, false],
        ['the empty part of the strip', { x: corner(s).cap.x + 180, y: corner(s).cap.y + 14 }, false, false],
        ['the pill again', cap, true, false],
        ['the clear panel area beside the pill', { x: s.win[0] + 4, y: cap.y }, false, true],
        ['far away', { x: cap.x + 300, y: cap.y + (where === 'top' ? 300 : -300) }, false, true],
      ];
      for (const [name, p, hand, through] of spots) {
        const moved = await debug(pill, { debug: 'mouse', kind: 'moved', ...p });
        const seen = await snapshot(pill);
        assert.equal(seen.hand, hand, `${where}: ${hand ? 'hand' : 'arrow'} over ${name}`);
        assert.deepEqual([moved.through, seen.ignores_mouse], [through, through], `${where}: clicks ${through ? 'pass through' : 'are taken'} over ${name}`);
      }
      pill.send({ type: 'card_dismiss' });
      pill.send(state('idle'));
      await sleep(300);
      const idle = await snapshot(pill);
      assert.equal(idle.card, null);
      await debug(pill, { debug: 'mouse', kind: 'moved', ...mid(idle.capsule) });
      assert.equal((await snapshot(pill)).hand, true, `${where}: hand over the resting pill too`);
      await debug(pill, { debug: 'mouse', kind: 'moved', x: cap.x + 300, y: cap.y + (where === 'top' ? 300 : -300) });
      assert.equal((await snapshot(pill)).hand, false);
    }
  });
});

test('the hand cursor code cannot stop the pill from starting and only touches the real pointer', () => {
  const panel = source('panel.rs');
  const hand = panel.slice(panel.indexOf('fn allow_cursor_in_background'), panel.indexOf('pub fn left_button_down'));
  for (const name of ['pointingHandCursor', 'arrowCursor', 'SetsCursorInBackground']) assert.ok(hand.includes(name), name);
  assert.match(hand, /libc::dlsym\(libc::RTLD_DEFAULT/, 'the system call is looked up at run time, never linked');
  assert.match(hand, /if main\.is_null\(\) \|\| set\.is_null\(\) \{ return; \}/, 'a missing system call is skipped');
  assert.match(hand, /if !HAND\.swap\(on, Ordering::SeqCst\) && !on \{ return; \}/, 'nothing runs while the pointer stays off the pill');
  assert.match(hand, /let real = mouse_location\(primary_h\);\s+if \(real\.0 - at\.0\)\.abs\(\) > 2\.0 \|\| \(real\.1 - at\.1\)\.abs\(\) > 2\.0 \{ return; \}/, 'the cursor is set only when the real pointer is at that spot');
  assert.ok(!/NSTrackingArea|addCursorRect|resetCursorRects/.test(panel), 'no tracking area or cursor rect: hover stays poll free');
  const app = source('app.rs');
  // native-pill-flush-footer: the footer's buttons show the hand too.
  assert.match(app, /CardHit::Footer\(x, y\) => self\.footer_hand\(x, y\), h => h\.points\(\)/);
  assert.match(source('card_layers.rs'), /CardHit::Menu \| CardHit::Model \| CardHit::Close \| CardHit::Row\(_\)/, 'the model button shows the hand too');
  assert.ok(app.indexOf('panel::point_hand(') > app.indexOf('fn refresh'), 'the hand is decided in the one refresh step, with click-through');
});
