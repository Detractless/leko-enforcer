// AC-003: the native pill reads and writes the same JSON lines as the web pill did.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { ROOT, msg, replay, sleep, startPill, state, waitFor } from '../pill-probe.mjs';

const read = (path) => readFileSync(resolve(ROOT, path), 'utf8');

test('the native pill speaks the same message protocol as the web pill', async () => {
  // Every message leko-voice sends has the same type names as before.
  const bridge = read('voice_rs/src/ui_bridge.rs');
  for (const type of ['state', 'draft', 'reply_card', 'reset', 'card_dismiss', 'audio_level']) {
    assert.match(bridge, new RegExp(`"type": "${type}"`), `voice still sends ${type}`);
  }
  // The voice side still acts on the push to talk actions the pill sends.
  const voice = read('voice_rs/src/main.rs');
  for (const action of ['ptt_start', 'ptt_end', 'ptt_cancel', 'stop']) {
    assert.ok(voice.includes(`"${action}"`), `voice reads ${action}`);
  }
  // The pill sends every action by its old name: voice actions go to the file and stdout.
  const app = read('ui/src/native/app.rs');
  assert.match(app, /"check" => emit\(&action\)/);
  assert.match(app, /a => write_action\(a\)/);
  assert.doesNotMatch(app, /hover_on|hover_off/, 'the pill sends no hover words');
  const moved = replay([{ t: 0, op: 'mouse', x: 5, y: 5 }, { t: 10, op: 'mouse', x: 9, y: 9 }]);
  assert.deepEqual(moved.map((r) => r.posts), [[], []], 'the pointer sends nothing');

  const out = replay([
    msg(0, state('thinking', { query: 'what is next' })),
    msg(100, { type: 'audio_level', level: 0.7 }),
    msg(200, state('speaking')),
    msg(300, { type: 'reply_card', text: 'Here is the plan.', duration_ms: 400 }),
    msg(400, { type: 'draft', id: 'd1', name: 'Gym', kind: 'task', description: '', intent: 'add' }),
    { t: 500, op: 'line', raw: '{not json' },
    { t: 600, op: 'line', raw: '"a string"' },
    msg(700, { type: 'mystery', state: 'unknown_state' }),
    msg(800, { type: 'reset' }),
    msg(900, { type: 'card_dismiss' }),
    msg(1000, state('idle')),
    { t: 1100, op: 'hotkey_down' },
    { t: 1400, op: 'hotkey_up' },
  ]);
  assert.equal(out[0].state, 'thinking');
  assert.equal(out[0].card.query, 'what is next', 'a thinking query shows in the card');
  assert.equal(out[2].state, 'speaking');
  assert.equal(out[3].card.active, true, 'reply_card opens the card');
  for (const i of [4, 5, 6, 7, 8]) {
    assert.equal(out[i].state, 'speaking', `line ${i} is ignored like the web pill did`);
    assert.equal(out[i].card.active, true, `line ${i} leaves the card alone`);
  }
  assert.equal(out[9].card.active, false, 'card_dismiss closes the card');
  assert.equal(out[10].state, 'idle');
  assert.deepEqual(out[11].posts, ['ptt_start']);
  assert.deepEqual(out[12].posts, ['ptt_end']);

  // A live pill ignores broken lines, keeps running, and exits when its input closes.
  const pill = startPill();
  try {
    assert.ok(await waitFor(() => pill.output().includes('{"action":"check"}'), 5000), 'check is sent at start');
    for (const line of ['{broken', '[]', '42', '{"type":"state","state":"thinking"}', '{"type":"audio_level","level":2}']) pill.send(line);
    await sleep(500);
    assert.equal(pill.child.exitCode, null, 'bad lines do not crash the pill');
    pill.close();
    const exit = await Promise.race([pill.exited, sleep(3000).then(() => null)]);
    assert.ok(exit, 'the pill exits when leko-voice closes its input');
    assert.equal(exit.code, 0, 'the exit is clean');
  } finally {
    pill.kill();
  }
});
