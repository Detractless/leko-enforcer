// AC-007 to AC-010: move mode, click-through and hover, push to talk, and stuck hold recovery.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { debug, mid, msg, outputLines, place, replay, scratch, sleep, snapshot, state, waitFor, withDebugPill } from '../pill-probe.mjs';

const center = (slot) => ({ x: slot[0] + slot[2] / 2, y: slot[1] + slot[3] / 2 });

test('move mode, arrow keys and drag move and save the pill', () => {
  const dir = scratch();
  const env = { LEKO_PILL_SUPPORT_DIR: dir };
  const saved = () => JSON.parse(readFileSync(join(dir, 'pill-position.json'), 'utf8'));

  const toggle = replay([{ t: 0, op: 'right_click' }, { t: 100, op: 'right_click' }], env);
  assert.deepEqual([toggle[0].move_mode, toggle[0].posts], [true, ['move_toggle']], 'right click starts move mode');
  assert.deepEqual([toggle[1].move_mode, toggle[1].posts], [false, ['move_toggle']], 'right click again ends it');

  const keys = replay([
    { t: 0, op: 'keyboard_move' },
    { t: 10, op: 'key', key: 'left' }, { t: 20, op: 'key', key: 'left' }, { t: 30, op: 'key', key: 'up' },
    { t: 40, op: 'key', key: 'commit' },
    { t: 50, op: 'restart' },
  ], env);
  const start = keys[0].slot;
  assert.deepEqual(keys[2].slot.slice(0, 2), [start[0] - 20, start[1]], 'each arrow moves one 10 point step');
  assert.deepEqual(keys[3].slot.slice(0, 2), [start[0] - 20, start[1] - 10]);
  assert.equal(keys[4].move_mode, false, 'Return drops the pill');
  assert.equal(saved()[0], start[0] - 20, 'the spot is saved');
  assert.deepEqual(keys[5].slot, keys[4].slot, 'and restored after a restart');

  const p = center(keys[5].slot);
  const drag = replay([
    { t: 0, op: 'right_click' },
    { t: 10, op: 'mouse', ...p }, { t: 20, op: 'down' },
    { t: 30, op: 'mouse', x: p.x - 200, y: p.y - 300 }, { t: 40, op: 'up' },
    { t: 50, op: 'right_click' }, { t: 60, op: 'restart' },
  ], env);
  assert.deepEqual(drag[2].posts, ['move_start'], 'a press in move mode starts a drag, not a voice turn');
  assert.deepEqual(drag[3].slot.slice(0, 2), [keys[5].slot[0] - 200, keys[5].slot[1] - 300], 'the drag moves the pill');
  assert.deepEqual(drag[4].posts, ['move_end']);
  assert.ok(drag.every((r) => !r.posts.some((a) => a.startsWith('ptt_'))), 'no voice action while moving');
  assert.deepEqual(drag[6].slot, drag[3].slot, 'the dragged spot survives a restart');

  // A saved spot on an unplugged display is pulled back onto the screen that is left.
  writeFileSync(join(dir, 'pill-position.json'), JSON.stringify([3000, 2000, 12]));
  const back = replay([{ t: 0, op: 'screens', screens: [[0, 0, 1280, 800]] }, { t: 10, op: 'restart' }], env)[1].slot;
  const c = center(back);
  const pill = [c.x - 56, c.y - 15, c.x + 56, c.y + 15];
  assert.ok(pill[0] >= 0 && pill[2] <= 1280 && pill[1] >= 0 && pill[3] <= 800, `the 112x30 pill is on screen: ${pill}`);
});

test('clicks pass through the clear area and hover is reported once', () => {
  const first = replay([{ t: 0, op: 'query' }])[0];
  const p = center(first.slot);
  const out = replay([
    { t: 0, op: 'mouse', x: 10, y: 10 },
    { t: 10, op: 'mouse', ...p }, { t: 20, op: 'mouse', x: p.x + 5, y: p.y }, { t: 30, op: 'mouse', x: p.x - 5, y: p.y },
    { t: 40, op: 'mouse', x: 10, y: 10 }, { t: 50, op: 'mouse', x: 20, y: 20 },
  ]);
  assert.equal(out[0].click_through, true, 'clicks pass through away from the pill');
  assert.deepEqual(out.map((r) => r.posts), [[], ['hover_on'], [], [], ['hover_off'], []], 'hover_on and hover_off once each');
  assert.equal(out[1].click_through, false, 'the pill takes clicks under the cursor');
  assert.deepEqual(out[1].size, [72, 24]);
  assert.equal(out[4].click_through, true);
});

test('press, hold, click and the hotkey send the same push to talk events', () => {
  const run = (down, up) => replay([
    { t: 0, op: down }, { t: 150, op: up },
    { t: 1000, op: down }, { t: 1500, op: up }, { t: 2500, op: 'query' },
    msg(3000, state('speaking')), { t: 3100, op: down }, { t: 3200, op: up },
    msg(5000, state('thinking')), { t: 5100, op: down }, { t: 5200, op: up },
  ]);
  const mouse = run('down', 'up');
  const hotkey = run('hotkey_down', 'hotkey_up');
  const posts = (out) => out.map((r) => r.posts);
  assert.deepEqual(posts(mouse), [['ptt_start'], ['ptt_cancel'], ['ptt_start'], ['ptt_end'], [], [], ['stop', 'ptt_start'], ['ptt_cancel'], [], ['stop', 'ptt_start'], ['ptt_cancel']]);
  assert.deepEqual(posts(hotkey), posts(mouse), 'the hotkey path is the mouse path');
  assert.equal(mouse[1].state, 'idle', 'a short tap starts no turn');
  assert.equal(mouse[3].state, 'listening', 'a long hold hands off to the turn');
  assert.deepEqual([mouse[6].state, mouse[7].state], ['held', 'stopped'], 'a click while speaking stops it');
});

test('a long hold or a lost mouse up never leaves the pill stuck', () => {
  const long = replay([
    { t: 0, op: 'down' }, { t: 149_000, op: 'query' }, { t: 150_000, op: 'up' },
    msg(152_000, state('thinking')), msg(155_000, state('speaking')), msg(158_000, state('idle')),
  ]);
  assert.deepEqual([long[1].state, long[1].hold], ['held', true], 'a held button keeps the hold');
  assert.deepEqual(long[2].posts, ['ptt_end'], 'a 150 s hold ends with ptt_end');
  assert.equal(long[5].state, 'idle', 'and the pill is idle after the reply');
  assert.equal(long[5].next_wake, null);

  const lost = replay([{ t: 0, op: 'down' }, { t: 1000, op: 'lost_up' }, { t: 1500, op: 'query' }, msg(1600, state('idle'))]);
  assert.equal(lost[1].state, 'held', 'no mouse-up arrived');
  assert.deepEqual(lost[2].posts, ['ptt_end'], 'the button watchdog ends the hold within 500 ms');
  assert.equal(lost[2].hold, false);
  assert.equal(lost[3].state, 'idle', 'idle from voice is obeyed');

  const capped = replay([{ t: 0, op: 'down' }, { t: 299_900, op: 'query' }, { t: 300_100, op: 'query' }]);
  assert.equal(capped[1].state, 'held');
  assert.deepEqual(capped[2].posts, ['ptt_end'], 'the 5 minute cap ends the hold');
  assert.equal(capped[2].hold, false);
});

test('a click or hold on the pill while thinking or speaking stops at once, card above or below', async () => {
  const reply = 'This answer keeps going for a while so the pill is still speaking when it is clicked.';
  await withDebugPill(async (pill) => {
    for (const where of ['bottom', 'top']) {
      for (const busy of ['thinking', 'speaking']) {
        for (const hold of [0, 700]) {
          const name = `${busy}, card ${where === 'bottom' ? 'above' : 'below'}, ${hold ? 'hold' : 'click'}`;
          await place(pill, where);
          if ((await snapshot(pill)).card) { await debug(pill, { debug: 'key', name: 'cancel' }); await sleep(300); }
          pill.send(state(busy, { query: 'What is next?' }));
          if (busy === 'speaking') pill.send({ type: 'reply_card', text: reply, query: 'What is next?', duration_ms: 6000 });
          await sleep(400);
          const s = await snapshot(pill);
          assert.equal(s.state, busy, `${name}: state`);
          assert.ok(s.card, `${name}: the card is open`);
          assert.equal(s.side, where === 'bottom' ? 'above' : 'below', `${name}: card side`);
          const seen = outputLines(pill).filter((l) => l.action).length;
          const at = mid(s.capsule);
          const down = await debug(pill, { debug: 'mouse', kind: 'down', ...at });
          assert.equal(down.through, false, `${name}: the pill takes the click, it does not pass through`);
          if (hold) await sleep(hold);
          await debug(pill, { debug: 'mouse', kind: 'up', ...at });
          const first = busy === 'thinking' ? 'stop' : 'hush';
          assert.ok(await waitFor(() => outputLines(pill).slice(seen).some((l) => l.action === first), 1000), `${name}: ${first} is sent`);
          await sleep(200);
          const sent = outputLines(pill).filter((l) => l.action).slice(seen).map((l) => l.action).filter((a) => ['stop', 'hush', 'thread_end'].includes(a) || a.startsWith('ptt'));
          const want = hold ? [first, 'ptt_start', 'ptt_end'] : [first, 'ptt_start', 'ptt_cancel', ...(busy === 'speaking' ? ['thread_end'] : [])];
          assert.deepEqual(sent, want, `${name}: the press sends ${first} first, then the new turn; a click on a reply also ends the thread`);
          const after = await snapshot(pill);
          const stays = Boolean(hold) && busy === 'speaking';
          assert.equal(after.card !== null, stays, `${name}: the card ${stays ? 'stays for the follow-up' : 'closes'}`);
          assert.ok(hold ? ['listening', 'thinking'].includes(after.state) : after.state === 'stopped', `${name}: a hold is in the new turn, a click shows stopped (${after.state})`);
          if (hold) pill.send(state('idle'));
          await debug(pill, { debug: 'mouse', kind: 'moved', x: at.x, y: at.y + 200 });
          assert.ok(await waitFor(async () => (await snapshot(pill)).state === 'idle', 2500), `${name}: back to idle`);
          const rest = await snapshot(pill);
          assert.equal(rest.ignores_mouse, true, `${name}: clicks pass through again once the pointer leaves`);
        }
      }
    }
  });
});
