import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { mountPillVm } from './test-pill-timings.mjs';

test('one block event produces one spoken reply card', () => {
  const vm = mountPillVm();
  vm.ctx.window.__lekoQueryPreview = { set() {}, get() { return ''; } };
  const text = 'example.com is blocked. website rule';
  vm.ctx.window.__leko_on_event({ type: 'reply_card', text });
  vm.ctx.window.__leko_on_event({ type: 'state', state: 'speaking', text, duration_ms: 100 });
  assert.equal(vm.els.card.hidden, false);
  assert.ok(vm.els['card-body'].textContent.includes('example.com'));
  assert.equal(vm.posted.length, 0);
  const active = vm.timers.filter((entry) => !entry.cleared && !entry.fired);
  assert.equal(active.length, 1);
});

test('v2 status produces one spoken reply card', () => {
  // Voice must speak the daemon's `speech` field first, then the older text fields.
  const bridge = readFileSync(new URL('../../voice_rs/src/ui_bridge.rs', import.meta.url), 'utf8');
  assert.ok(bridge.includes('["speech", "text", "message", "reply"]'));
  const runtime = readFileSync(new URL('../../voice_rs/src/main.rs', import.meta.url), 'utf8');
  assert.ok(runtime.includes('handoff_speech(&handoff)'));
  const vm = mountPillVm();
  vm.ctx.window.__lekoQueryPreview = { set() {}, get() { return ''; } };
  const text = 'youtube.com is paused for Work Focus until 5:00 PM.';
  vm.ctx.window.__leko_on_event({ type: 'reply_card', text });
  vm.ctx.window.__leko_on_event({ type: 'state', state: 'speaking', text, duration_ms: 100 });
  assert.equal(vm.els.card.hidden, false);
  assert.ok(vm.els['card-body'].textContent.includes('youtube.com'));
  assert.equal(vm.posted.length, 0);
});

test('block speech audio levels animate waveform bars', () => {
  const vm = mountPillVm();
  vm.ctx.window.__lekoQueryPreview = { set() {}, get() { return ''; } };
  const text = 'youtube.com is blocked by your always-on schedule.';
  vm.ctx.window.__leko_on_event({ type: 'reply_card', text });
  vm.ctx.window.__leko_on_event({ type: 'state', state: 'speaking', text, duration_ms: 100 });
  vm.ctx.window.__leko_on_event({ type: 'audio_level', level: 0.8 });
  for (const at of [1000, 1010, 1020, 1030]) vm.frame(at);
  const peak = Math.max(...vm.els.bars.children.map((bar) => parseFloat(bar.style.height)));
  assert.ok(peak > 2.5, `expected animated bars, got ${peak}`);
  vm.ctx.window.__leko_on_event({ type: 'audio_level', level: 0 });
  for (const at of [1040, 1050, 1060, 1070, 1080, 1090, 1100]) vm.frame(at);
  const settled = Math.max(...vm.els.bars.children.map((bar) => parseFloat(bar.style.height)));
  assert.ok(settled < peak, `expected bars to settle, got ${settled}`);
  assert.ok(vm.els.pill.className.includes('state-speaking'));
});
