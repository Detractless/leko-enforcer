// One hotkey hold interrupts and talks: a press while she thinks or speaks stops that turn and
// listens in the same hold; a quick tap only stops. The mouse on the pill only clicks: it
// stops her and ends the thread, and never records. And the pointer becomes a hand over the
// pill and over the bar's model button, and not over the rest of the bar.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { ROOT, corner, debug, mid, msg, outputLines, place, replay, sleep, snapshot, state, withDebugPill } from '../pill-probe.mjs';

const QUERY = 'What is on my list today?';
const REPLY = { type: 'reply_card', text: 'An old reply that is still being spoken.', query: QUERY, duration_ms: 9000 };
const source = (name) => readFileSync(resolve(ROOT, 'ui/src/native', name), 'utf8');
const posts = (out) => out.flatMap((r) => r.posts);
/** What leko-voice sends back for `stop` and then `ptt_start`. */
const echoes = (t) => [msg(t, { type: 'card_dismiss' }), msg(t + 1, { type: 'reset' }), msg(t + 2, state('idle')), msg(t + 3, state('listening'))];
/** Only the hotkey holds to talk; the mouse on the pill clicks (see the mouse tests below). */
const PATHS = [['hotkey_down', 'hotkey_up', 'hotkey']];
/** The same busy turns with a card open, the way the voice sends them. */
const busyOps = (busy) => [msg(0, state(busy, { query: QUERY })), ...(busy === 'speaking' ? [msg(5, REPLY)] : [])];

test('a mouse press and release while she thinks or speaks is a click: it stops her, ends the thread and never records', () => {
  for (const busy of ['thinking', 'speaking']) {
    const out = replay([...busyOps(busy), { t: 1000, op: 'down' }, { t: 1900, op: 'up' }, msg(2600, state('thinking', { query: 'A new question' })), msg(3400, state('speaking')), msg(6000, state('idle'))]);
    const [open, press, release] = busy === 'thinking' ? [out[0], out[1], out[2]] : [out[1], out[2], out[3]];
    assert.equal(open.card.active, true, `${busy}: the card is open before the press`);
    assert.deepEqual([press.posts, press.hold, press.click_through, press.state], [[], false, false, busy], `${busy}: the press posts nothing and starts no hold`);
    assert.deepEqual(release.posts, ['card_dismiss', 'stop', 'thread_end'], `${busy}: the release stops her, then ends the thread`);
    assert.deepEqual([release.state, release.hold, release.card.active], ['stopped', false, false], `${busy}: stopped, no hold, the card closed`);
    assert.ok(!out.some((r) => r.posts.some((a) => a === 'hush' || a.startsWith('ptt'))), `${busy}: no recording is ever started`);
    assert.deepEqual([out.at(-1).state, out.at(-1).next_wake], ['idle', null], `${busy}: idle at the end with nothing left to run`);
  }
});

test('one hotkey hold while she thinks or speaks stops her and records the new request in the same press', () => {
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

test('a quick hotkey tap while she thinks or speaks only stops, up to 200 ms; a quick mouse tap is the same click as a long one', () => {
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
  const edge = (ms) => replay([msg(0, state('speaking')), { t: 1000, op: 'hotkey_down' }, { t: 1000 + ms, op: 'hotkey_up' }])[2];
  assert.deepEqual([edge(200).posts, edge(200).state], [['ptt_cancel'], 'stopped'], '200 ms is still a tap');
  assert.deepEqual([edge(201).posts, edge(201).state], [['ptt_end'], 'listening'], '201 ms is a hold');

  // The mouse has no tap or hold: any press and release is one click, short or long.
  for (const busy of ['thinking', 'speaking']) {
    const out = replay([...busyOps(busy), { t: 1000, op: 'down' }, { t: 1150, op: 'up' }, { t: 2300, op: 'query' }, { t: 2400, op: 'query' }]);
    const at = busy === 'thinking' ? 0 : 1;
    assert.deepEqual([out[at + 2].posts, out[at + 2].state, out[at + 2].hold], [['card_dismiss', 'stop', 'thread_end'], 'stopped', false], `${busy}: a quick mouse tap stops her and ends the thread`);
    assert.equal(out[at + 3].state, 'stopped', `${busy}: the stopped look stays for its 1.2 s`);
    assert.deepEqual([out[at + 4].state, out[at + 4].next_wake], ['idle', null], `${busy}: then idle with nothing left to run`);
    assert.ok(!out.some((r) => r.posts.some((a) => a.startsWith('ptt'))), `${busy}: a tap never records`);
  }
  const click = (ms) => replay([msg(0, state('speaking')), msg(5, REPLY), { t: 1000, op: 'down' }, { t: 1000 + ms, op: 'up' }])[3];
  assert.deepEqual([click(200).posts, click(200).state], [['card_dismiss', 'stop', 'thread_end'], 'stopped'], '200 ms is a click');
  assert.deepEqual([click(201).posts, click(201).state], [['card_dismiss', 'stop', 'thread_end'], 'stopped'], 'and 201 ms is the same click, not a hold');
});

test('the hotkey hold that interrupts keeps the reply card, hushes her and ignores late messages from the old turn; a mouse press keeps it until the click ends it', () => {
  // The mouse press on the same open reply card: nothing happens until the release closes it.
  const click = replay([msg(0, state('thinking', { query: QUERY })), msg(100, state('speaking', { duration_ms: 9000 })), msg(150, REPLY), { t: 1000, op: 'down' }, { t: 1900, op: 'up' }]);
  assert.deepEqual([click[3].posts, click[3].state, click[3].card.visible, click[3].hold], [[], 'speaking', true, false], 'the mouse press changes nothing: no hush, no recording, the card stays');
  assert.deepEqual([click[4].posts, click[4].state, click[4].card.visible], [['card_dismiss', 'stop', 'thread_end'], 'stopped', false], 'the release is a click that closes the card, stops her and ends the thread');
  const out = replay([
    msg(0, state('thinking', { query: QUERY })), msg(100, state('speaking', { duration_ms: 9000 })), msg(150, REPLY),
    { t: 1000, op: 'hotkey_down' },
    msg(1040, state('thinking', { query: QUERY })), msg(1080, REPLY), msg(1120, state('speaking')), msg(1160, state('stopped')),
    { t: 1800, op: 'hotkey_up' },
  ]);
  assert.equal(out[2].card.visible, true, 'the reply card is open before the press');
  assert.deepEqual(out[3].posts, ['hush', 'ptt_start']);
  assert.equal(out[3].card.visible, true, 'the thread stays on screen');
  for (const late of out.slice(4, 8)) {
    assert.deepEqual([late.state, late.hold, late.card.visible, late.posts], ['held', true, true, []], 'a late message from the hushed turn changes nothing');
  }
  assert.deepEqual(out[8].posts, ['ptt_end'], 'the release still ends the new recording');
});

test('an interrupting hotkey hold can never get stuck (lost focus, the 5 minute cap); a mouse press holds nothing, so a lost mouse-up cannot strand it', () => {
  // A mouse press starts no hold, so there is nothing for the watchdog to end.
  const lost = replay([msg(0, state('speaking')), { t: 1000, op: 'down' }, { t: 2000, op: 'lost_up' }, { t: 2500, op: 'query' }, msg(2600, state('idle'))]);
  assert.deepEqual([lost[2].state, lost[2].hold], ['speaking', false], 'no mouse-up arrived, and no hold was started');
  assert.deepEqual([lost[3].posts, lost[3].hold], [[], false], 'nothing is posted while the release is missing');
  assert.equal(lost[4].state, 'idle');

  const mouseBlur = replay([msg(0, state('thinking')), { t: 1000, op: 'down' }, { t: 1600, op: 'blur' }]);
  assert.deepEqual([mouseBlur[2].posts, mouseBlur[2].hold, mouseBlur[2].state], [[], false, 'thinking'], 'losing focus with the mouse down changes nothing');

  const blur = replay([msg(0, state('thinking')), { t: 1000, op: 'hotkey_down' }, { t: 1600, op: 'blur' }]);
  assert.deepEqual([blur[2].posts, blur[2].hold], [['ptt_end'], false], 'losing focus ends the hold');

  const capped = replay([msg(0, state('speaking')), { t: 1000, op: 'hotkey_down' }, { t: 300_900, op: 'query' }, { t: 301_100, op: 'query' }]);
  assert.deepEqual([capped[2].state, capped[2].hold], ['held', true]);
  assert.deepEqual([capped[3].posts, capped[3].hold], [['ptt_end'], false], 'the 5 minute cap ends the hold');

  // Closing the card still only stops: it never starts a recording.
  const close = replay([msg(0, state('speaking')), msg(10, REPLY), { t: 500, op: 'close' }, { t: 1800, op: 'query' }]);
  assert.deepEqual([close[2].state, close[2].posts.filter((a) => a === 'stop' || a === 'thread_end' || a.startsWith('ptt'))], ['stopped', ['stop', 'thread_end']]);
  assert.equal(close[3].state, 'idle');

  const ctrl = source('controller.rs');
  assert.ok(!ctrl.includes('stop_press'), 'the old "press only stops" switch is gone');
  const plans = source('thread/hold_rule.rs');
  assert.ok(plans.includes('posts: &["stop", "ptt_start"]'), 'stop is planned before ptt_start');
  assert.match(ctrl.slice(ctrl.indexOf('pub fn pointer_down')), /hold_plan/, 'the press follows the hold plan');
});

test('the pointer is a hand over the model button, and an arrow everywhere else, the resting pill included', { timeout: 60_000 }, async () => {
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
        ['the card body', mid(s.card), false, false],
        ['the model button', corner(s).modelPt, true, false],
        ['the empty part of the strip', { x: corner(s).cap.x + 180, y: corner(s).cap.y + 16 }, false, false],
        ['the right end of the strip, where the X used to be', { x: corner(s).cap.x + 333, y: corner(s).cap.y + 16 }, false, false],
        // While the bar is open the window is only the bar plus a 16 pt clear margin; the pill is not drawn.
        ['the clear window margin beside the column', { x: s.card[0] - 8, y: mid(s.card).y }, false, true],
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
      await sleep(450);
      const idle = await snapshot(pill);
      assert.equal(idle.card, null);
      assert.ok(idle.anchor.capsule, `${where}: the pill is drawn again after the bar has shrunk`);
      // pill-at-rest AC-005: the pointer over the resting pill is a plain arrow and sends nothing.
      const before = outputLines(pill).filter((l) => l.action).length;
      const over = await debug(pill, { debug: 'mouse', kind: 'moved', ...mid(idle.slot) });
      assert.equal(over.through, false, `${where}: the resting pill still takes the click`);
      assert.equal((await snapshot(pill)).hand, false, `${where}: a plain arrow over the resting pill, no hand`);
      assert.equal(outputLines(pill).filter((l) => l.action).length, before, `${where}: hovering the resting pill sends nothing`);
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
  assert.match(source('card_layers.rs'), /CardHit::Model \| CardHit::Row\(_\)/, 'the model button shows the hand too');
  assert.ok(app.indexOf('panel::point_hand(') > app.indexOf('fn refresh'), 'the hand is decided in the one refresh step, with click-through');
});
