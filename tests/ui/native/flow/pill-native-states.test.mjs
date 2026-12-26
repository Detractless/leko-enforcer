// AC-004 and AC-005: state sizes, marks and timing, and the pure gray palette.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { ROOT, msg, render, replay, sleep, startPill, state, waitFor } from '../pill-probe.mjs';

const SAME = [55, 55];

test('every pill state is the same 55x55 box carrying the 26 pt eye, with the same timing as before', () => {
  const out = replay([
    { t: 0, op: 'msg', msg: state('idle') },
    { t: 10, op: 'mouse', x: 5, y: 5 },
    { t: 20, op: 'mouse', x: 6, y: 6 },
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
  for (const [i, r] of out.entries()) {
    assert.deepEqual([r.size, r.eye], [SAME, 26], `step ${i} (${r.state}): the same size and the same eye`);
    for (const old of ['bars', 'bar_heights', 'dash', 'label', 'hovered', 'word', 'logo'])assert.equal(old in r, false, `step ${i}: no ${old} any more`);
  }
  assert.equal(at(0).next_wake, null, 'idle books no wake');
  assert.deepEqual(at(1).posts.concat(at(2).posts), [], 'the pointer sends no word');
  assert.equal(at(3).state, 'timer');
  assert.equal(at(4).state, 'listening');
  assert.deepEqual([at(5).state, at(5).posts], ['held', ['ptt_start']]);
  assert.equal(at(6).state, 'thinking');
  assert.equal(at(7).state, 'speaking');
  assert.equal(at(10).state, 'stopped');
  assert.equal(at(11).state, 'stopped', 'stopped holds for 1.2 s');
  assert.equal(at(12).state, 'idle', 'then idle');
  assert.equal(at(13).state, 'error');
  assert.equal(at(14).state, 'error', 'error holds for 2.2 s');
  assert.equal(at(15).state, 'idle');
  assert.equal(at(16).state, 'blocked');
  assert.equal(at(17).state, 'blocked', 'blocked holds for 2.2 s');
  assert.equal(at(18).state, 'idle');
  assert.equal(at(18).next_wake, null, 'back at idle nothing is scheduled');
});

function scenes(theme) {
  const list = [];
  let t = 0;
  const add = (extra) => { list.push({ theme, t, ...extra }); };
  add({ msgs: [state('idle')] });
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

  // Everything is gray: the pill (fill, edge and mark), the chat column and the message bar, which
  // follow the theme: pill fill and mark, column fill and bar line.
  const expect = {
    dark: { column: '#1B1B1B', line: '#444444', fill: '#111111', ink: '#F2F2F2' },
    light: { column: '#E8E8E8', line: '#B0B0B0', fill: '#F0F0F0', ink: '#141414' },
  };
  for (const theme of ['dark', 'light']) {
    const out = render(scenes(theme));
    const want = expect[theme];
    for (const r of out) {
      assert.ok(r.render.painted > 0, `${theme} ${r.state} draws something`);
      assert.equal(r.render.non_gray, 0, `${theme} ${r.state}: every pixel has r = g = b, the pill included`);
      if (!r.card) assert.ok(has(r, want.fill) || has(r, want.ink), `${theme} ${r.state}: the pill wears the bar's fill (or the ink color when solid)`);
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

