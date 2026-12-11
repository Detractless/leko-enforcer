import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { replayOps } from './test-pill-timings.mjs';

const msg = (t, message) => ({ t, op: 'msg', msg: message });
const card = (t, text) => msg(t, { type: 'reply_card', text });
const speak = (t, text) => msg(t, { type: 'state', state: 'speaking', text, duration_ms: 100 });
const posts = (out) => out.flatMap((r) => r.posts);

test('one block event produces one spoken reply card', () => {
  const text = 'example.com is blocked. website rule';
  const out = replayOps([card(1000, text), speak(1000, text), { t: 1200, op: 'query' }]);
  assert.equal(out[2].card.active, true);
  assert.ok(out[2].card.body.includes('example.com'));
  assert.equal(posts(out).length, 0);
  assert.equal(out[2].card.columns.length, 0, 'one plain card, no table');
});

test('v2 status produces one spoken reply card', () => {
  // Voice must speak the daemon's `speech` field first, then the older text fields.
  const bridge = readFileSync(new URL('../../../voice_rs/src/ui_bridge.rs', import.meta.url), 'utf8');
  assert.ok(bridge.includes('["speech", "text", "message", "reply"]'));
  const runtime = readFileSync(new URL('../../../voice_rs/src/main.rs', import.meta.url), 'utf8');
  assert.ok(runtime.includes('handoff_speech(&handoff)'));
  const text = 'youtube.com is paused for Work Focus until 5:00 PM.';
  const out = replayOps([card(1000, text), speak(1000, text), { t: 1200, op: 'query' }]);
  assert.equal(out[2].card.active, true);
  assert.ok(out[2].card.body.includes('youtube.com'));
  assert.equal(posts(out).length, 0);
});

test('block speech audio levels animate waveform bars', () => {
  const text = 'youtube.com is blocked by your always-on schedule.';
  const out = replayOps([
    card(1000, text), speak(1000, text),
    msg(1000, { type: 'audio_level', level: 0.8 }),
    { t: 1030, op: 'query' },
    msg(1040, { type: 'audio_level', level: 0 }),
    { t: 1400, op: 'query' },
  ]);
  const peak = Math.max(...out[3].bar_heights);
  assert.ok(peak > 2.5, `expected animated bars, got ${peak}`);
  const settled = Math.max(...out[5].bar_heights);
  assert.ok(settled < peak, `expected bars to settle, got ${settled}`);
  assert.equal(out[5].state, 'speaking');
});
