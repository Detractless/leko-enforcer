// AC-004 and AC-005: state sizes, marks and timing, and the pure gray palette.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { ROOT, msg, render, replay, sleep, startPill, state, waitFor } from '../pill-probe.mjs';

const maxHeight = (report) => Math.max(...report.bar_heights);

test('every pill state has the same size, marks and timing as the web pill', () => {
  const out = replay([
    { t: 0, op: 'msg', msg: state('idle') },
    { t: 10, op: 'hover', on: true },
    { t: 20, op: 'hover', on: false },
    msg(100, state('timer', { timer: '04:59' })),
    msg(200, state('listening')),
    { t: 300, op: 'hotkey_down' },
    msg(400, state('thinking')),
    msg(500, state('speaking')),
    msg(520, { type: 'audio_level', level: 1 }),
    msg(1000, state('speaking')),
    msg(2000, state('stopped')),
    { t: 3190, op: 'query' },
    { t: 3210, op: 'query' },
    msg(4000, state('error')),
    { t: 6190, op: 'query' },
    { t: 6210, op: 'query' },
    msg(7000, state('blocked')),
    { t: 9190, op: 'query' },
    { t: 9210, op: 'query' },
  ]);
  const at = (i) => out[i];
  assert.deepEqual([at(0).size, at(0).bars, at(0).dash, at(0).label], [[54, 16], 0, true, ''], 'idle is a tiny textless capsule');
  assert.equal(at(0).next_wake, null, 'idle books no wake');
  assert.deepEqual(at(1).size, [72, 24], 'hover grows idle to 72x24');
  assert.deepEqual(at(2).size, [54, 16]);
  assert.deepEqual(at(3).size, [68, 24]);
  assert.match(at(3).label, /^\d{2}:\d{2}$/, 'the quiet timer shows mm:ss');
  assert.deepEqual([at(4).state, at(4).size, at(4).bars], ['listening', [112, 30], 7]);
  assert.deepEqual([at(5).state, at(5).bars, at(5).posts], ['held', 7, ['ptt_start']]);
  assert.deepEqual([at(6).state, at(6).size, at(6).bars, at(6).label], ['thinking', [82, 28], 0, '']);
  assert.deepEqual([at(7).state, at(7).bars], ['speaking', 7]);
  assert.ok(maxHeight(at(8)) > maxHeight(at(9)) + 1, `bars follow audio_level: ${maxHeight(at(8))} vs ${maxHeight(at(9))}`);
  assert.deepEqual([at(10).state, at(10).bars], ['stopped', 7]);
  assert.equal(at(11).state, 'stopped', 'stopped holds for 1.2 s');
  assert.equal(at(12).state, 'idle', 'then idle');
  assert.deepEqual([at(13).state, at(13).size, at(13).label], ['error', [92, 28], 'Error']);
  assert.equal(at(14).state, 'error', 'error holds for 2.2 s');
  assert.equal(at(15).state, 'idle');
  assert.deepEqual([at(16).state, at(16).size, at(16).label], ['blocked', [92, 28], 'Rule is on']);
  assert.equal(at(17).state, 'blocked', 'blocked holds for 2.2 s');
  assert.equal(at(18).state, 'idle');
  assert.equal(at(18).next_wake, null, 'back at idle nothing is scheduled');
});

function scenes(theme) {
  const list = [];
  let t = 0;
  const add = (extra) => { list.push({ theme, t, ...extra }); };
  add({ msgs: [state('idle')] });
  add({ hover: true });
  for (const name of ['listening', 'speaking']) {
    t += 1000; add({ msgs: [state(name)] });
    for (let i = 0; i < 8; i += 1) { t += 30; add({ msgs: [{ type: 'audio_level', level: 1 }] }); }
  }
  t += 1000; add({ msgs: [state('thinking')] });
  for (let i = 0; i < 12; i += 1) { t += 100; add({}); }
  t += 100; add({ msgs: [state('stopped')] });
  t += 5000; add({ msgs: [state('error')] });
  t += 5000; add({ msgs: [state('idle')] });
  t += 100; add({ msgs: [state('speaking'), { type: 'reply_card', text: 'A gray card.\n\n| Day | Plan |\n| --- | --- |\n| Mon | Gym |' }] });
  t += 3000; add({});
  return list;
}

const has = (report, hex) => report.render.levels.some(([level]) => level === hex);

test('light and dark palettes are pure gray and follow the settings file', async () => {
  const source = readFileSync(resolve(ROOT, 'ui/src/native/palette.rs'), 'utf8');
  for (const hex of ['0x11', '0xFF', '0xD6', '0xB4', '0x74', '0x44']) assert.ok(source.includes(`hex(${hex})`), `dark uses ${hex}`);
  assert.doesNotMatch(source, /rgb\(|Color::from|srgb/i, 'no colored constructors');

  // The robot is colored on purpose (it keeps the same look in both themes); gray is still the
  // rule for the chat column and the message bar, which follow the theme: column fill and bar line.
  const expect = {
    dark: { column: '#1B1B1B', line: '#444444' },
    light: { column: '#E8E8E8', line: '#B0B0B0' },
  };
  for (const theme of ['dark', 'light']) {
    const out = render(scenes(theme));
    const want = expect[theme];
    for (const r of out) {
      assert.ok(r.render.painted > 0, `${theme} ${r.state} draws something`);
      assert.ok(r.render.non_gray > 0, `${theme} ${r.state}: the robot is colored on purpose`);
      assert.ok(has(r, '#FEFEFE'), `${theme} ${r.state}: the robot keeps its white parts`);
      assert.equal(r.render.column_non_gray === undefined, !r.card, `${theme} ${r.state}: the column report is there exactly when the column shows`);
      if (r.card) assert.equal(r.render.column_non_gray, 0, `${theme} ${r.state}: every column pixel has r = g = b`);
    }
    const cards = out.filter((r) => r.card);
    assert.ok(cards.length > 0, `${theme} card scene drew the card`);
    for (const r of cards) {
      assert.ok(has(r, want.column), `${theme} column fill ${want.column}`);
      assert.ok(has(r, want.line), `${theme} bar line ${want.line}`);
    }
  }

  // A theme change in the settings file reaches a running pill within 2 seconds.
  const pill = startPill();
  try {
    assert.ok(await waitFor(() => pill.output().includes('"check"'), 5000), 'the pill started without a settings file');
    await sleep(300);
    const config = join(pill.supportDir, 'pill-config.json');
    const changed = Date.now();
    writeFileSync(config, JSON.stringify({ theme: 'light', anchor: 'bottom-center', quietTimer: false }));
    assert.ok(await waitFor(() => pill.errors().includes('theme light'), 2000), `light theme within 2 s: ${pill.errors()}`);
    console.log(`# theme change seen after ${Date.now() - changed} ms`);
    writeFileSync(config, '{ not json');
    await sleep(500);
    assert.equal(pill.child.exitCode, null, 'an unreadable settings file keeps the last good theme');
  } finally {
    pill.close();
    await Promise.race([pill.exited, sleep(3000)]);
    pill.kill();
  }
});

