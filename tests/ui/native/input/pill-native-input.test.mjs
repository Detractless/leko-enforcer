// AC-007 to AC-010: move mode, click-through and hover, push to talk, and stuck hold recovery.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { debug, mid, msg, outputLines, place, replay, scratch, sleep, snapshot, state, waitFor, withDebugPill } from '../pill-probe.mjs';

const center = (slot) => ({ x: slot[0] + slot[2] / 2, y: slot[1] + slot[3] / 2 });

test('a drag moves and saves the pill, and never opens the card or talks', () => {
  const dir = scratch();
  const env = { LEKO_PILL_SUPPORT_DIR: dir };
  const start = replay([{ t: 0, op: 'query' }], env)[0].slot;
  const p = center(start);
  const drag = replay([
    { t: 10, op: 'mouse', ...p }, { t: 20, op: 'down' },
    { t: 30, op: 'mouse', x: p.x - 200, y: p.y - 300 }, { t: 40, op: 'up' }, { t: 60, op: 'restart' },
  ], env);
  assert.deepEqual(drag[1].posts, [], 'a press alone posts nothing');
  assert.deepEqual(drag[2].slot.slice(0, 2), [start[0] - 200, start[1] - 300], 'the drag moves the pill');
  assert.equal(drag[3].card.active, false, 'a drag never opens the card');
  assert.ok(drag.every((r) => !r.posts.some((a) => a.startsWith('ptt_'))), 'no voice action while moving');
  assert.deepEqual(drag[4].slot, drag[2].slot, 'the dragged spot survives a restart');

  // A saved spot on an unplugged display falls back to the anchor spot on the screen that is left.
  writeFileSync(join(dir, 'pill-position.json'), JSON.stringify([3000, 2000, 60, 24]));
  const back = replay([{ t: 0, op: 'screens', screens: [[0, 0, 1280, 800]] }, { t: 10, op: 'restart' }], env)[1].slot;
  const edges = [back[0], back[1], back[0] + back[2], back[1] + back[3]];
  assert.deepEqual([back[2], back[3]], [60, 24], 'the pill keeps its size');
  assert.ok(edges[0] >= 0 && edges[2] <= 1280 && edges[1] >= 0 && edges[3] <= 800, `the ${back[2]}x${back[3]} pill is on screen: ${edges}`);
});

test('clicks pass through the clear area and the pointer on the pill changes nothing', () => {
  const first = replay([{ t: 0, op: 'query' }])[0];
  const p = center(first.slot);
  const out = replay([
    { t: 0, op: 'mouse', x: 10, y: 10 },
    { t: 10, op: 'mouse', ...p }, { t: 20, op: 'mouse', x: p.x + 5, y: p.y }, { t: 30, op: 'mouse', x: p.x - 5, y: p.y },
    { t: 40, op: 'mouse', x: 10, y: 10 }, { t: 50, op: 'mouse', x: 20, y: 20 },
  ]);
  assert.equal(out[0].click_through, true, 'clicks pass through away from the pill');
  assert.deepEqual(out.map((r) => r.posts), [[], [], [], [], [], []], 'the pointer sends no word');
  assert.equal(out[1].click_through, false, 'the pill takes clicks under the cursor');
  assert.deepEqual(out.map((r) => r.size), out.map(() => [60, 24]), 'the pill never changes size under the pointer');
  assert.equal(out[4].click_through, true);
});

test('the hotkey holds to talk; a mouse press and release is a click that opens or closes the card and never talks', () => {
  const run = (down, up) => replay([
    { t: 0, op: down }, { t: 150, op: up },
    { t: 1000, op: down }, { t: 1500, op: up }, { t: 2500, op: 'query' },
    msg(3000, state('speaking')), { t: 3100, op: down }, { t: 3200, op: up },
    msg(5000, state('thinking')), { t: 5100, op: down }, { t: 5200, op: up },
  ]);
  const mouse = run('down', 'up');
  const hotkey = run('hotkey_down', 'hotkey_up');
  const posts = (out) => out.map((r) => r.posts);
  assert.deepEqual(posts(hotkey), [['ptt_start'], ['ptt_cancel'], ['ptt_start'], ['ptt_end'], [], [], ['stop', 'ptt_start'], ['ptt_cancel'], [], ['stop', 'ptt_start'], ['ptt_cancel']]);
  assert.equal(hotkey[1].state, 'idle', 'a short tap starts no turn');
  assert.equal(hotkey[3].state, 'listening', 'a long hold hands off to the turn');
  assert.deepEqual([hotkey[6].state, hotkey[7].state], ['held', 'stopped'], 'a hotkey press while speaking stops it');
  // The mouse only clicks: a click opens the card, the next click closes it, none talks.
  assert.deepEqual(posts(mouse), [[], [], [], ['card_dismiss', 'thread_end'], [], [], [], [], [], [], ['card_dismiss', 'stop', 'thread_end']]);
  assert.ok(mouse.every((r) => !r.hold && r.posts.every((a) => a !== 'hush' && !a.startsWith('ptt'))), 'a mouse press never holds or talks');
  assert.deepEqual([mouse[1].card.active, mouse[3].card.active], [true, false], 'a click opens the card, the next click closes it');
  assert.deepEqual([mouse[6].state, mouse[7].state, mouse[7].card.active], ['speaking', 'speaking', true], 'a click while speaking only opens the card');
  assert.deepEqual([mouse[9].state, mouse[10].state], ['thinking', 'stopped'], 'a click while thinking with the card open stops and ends the thread');
});

test('a long hotkey hold, a long mouse press or a lost mouse up never leaves the pill stuck', () => {
  const long = replay([
    { t: 0, op: 'hotkey_down' }, { t: 149_000, op: 'query' }, { t: 150_000, op: 'hotkey_up' },
    msg(152_000, state('thinking')), msg(155_000, state('speaking')), msg(158_000, state('idle')),
  ]);
  assert.deepEqual([long[1].state, long[1].hold], ['held', true], 'a held key keeps the hold');
  assert.deepEqual(long[2].posts, ['ptt_end'], 'a 150 s hold ends with ptt_end');
  assert.equal(long[5].state, 'idle', 'and the pill is idle after the reply');
  assert.equal(long[5].next_wake, null);

  // A mouse press is only a click: a 150 s press starts no hold and talks to nobody.
  const press = replay([
    { t: 0, op: 'down' }, { t: 149_000, op: 'query' }, { t: 150_000, op: 'up' },
    msg(152_000, state('thinking')), msg(155_000, state('speaking')), msg(158_000, state('idle')),
  ]);
  assert.deepEqual([press[1].state, press[1].hold, press[1].click_through], ['idle', false, false], 'the button down starts no hold; the pill keeps taking the click');
  assert.deepEqual([press[2].posts, press[2].card.active, press[2].click_through], [[], true, true], 'the release is a click that opens the card and posts nothing');
  assert.ok(press.every((r) => !r.hold && !r.posts.some((a) => a.startsWith('ptt'))), 'no hold and no recording at any step');
  assert.deepEqual([press[5].state, press[5].next_wake], ['idle', 188_000], 'the pill is idle after the reply; only the 30 s card timer is left');

  const lost = replay([{ t: 0, op: 'down' }, { t: 1000, op: 'lost_up' }, { t: 1500, op: 'query' }, msg(1600, state('idle'))]);
  assert.deepEqual([lost[1].state, lost[1].hold], ['idle', false], 'a mouse press holds nothing, so a lost mouse up cannot strand a hold');
  assert.deepEqual([lost[2].posts, lost[2].hold, lost[2].next_wake], [[], false, null], 'nothing is posted and nothing is left to wake');
  assert.equal(lost[3].state, 'idle', 'idle from voice is obeyed');

  const capped = replay([{ t: 0, op: 'hotkey_down' }, { t: 299_900, op: 'query' }, { t: 300_100, op: 'query' }]);
  assert.equal(capped[1].state, 'held');
  assert.deepEqual(capped[2].posts, ['ptt_end'], 'the 5 minute cap ends the hold');
  assert.equal(capped[2].hold, false);
});

test('a click on the pill, short or long, while thinking or speaking stops and ends the thread, card above or below', async () => {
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
          assert.ok(await waitFor(() => outputLines(pill).slice(seen).some((l) => l.action === 'stop'), 1000), `${name}: stop is sent`);
          await sleep(200);
          const sent = outputLines(pill).filter((l) => l.action).slice(seen).map((l) => l.action).filter((a) => ['stop', 'hush', 'thread_end'].includes(a) || a.startsWith('ptt'));
          assert.deepEqual(sent, ['stop', 'thread_end'], `${name}: a click, however long the press, stops the voice and ends the thread; it never talks`);
          const after = await snapshot(pill);
          assert.equal(after.card, null, `${name}: the card closes`);
          assert.equal(after.state, 'stopped', `${name}: the pill shows stopped (${after.state})`);
          await debug(pill, { debug: 'mouse', kind: 'moved', x: at.x, y: at.y + 200 });
          assert.ok(await waitFor(async () => (await snapshot(pill)).state === 'idle', 2500), `${name}: back to idle`);
          const rest = await snapshot(pill);
          assert.equal(rest.ignores_mouse, true, `${name}: clicks pass through again once the pointer leaves`);
        }
      }
    }
  });
});
