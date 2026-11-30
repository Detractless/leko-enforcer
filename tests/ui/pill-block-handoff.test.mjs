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
  const runtime = readFileSync(new URL('../../voice/session/runtime.py', import.meta.url), 'utf8');
  assert.ok(runtime.includes('data.get("speech")'));
  const vm = mountPillVm();
  vm.ctx.window.__lekoQueryPreview = { set() {}, get() { return ''; } };
  const text = 'youtube.com is paused for Work Focus until 5:00 PM.';
  vm.ctx.window.__leko_on_event({ type: 'reply_card', text });
  vm.ctx.window.__leko_on_event({ type: 'state', state: 'speaking', text, duration_ms: 100 });
  assert.equal(vm.els.card.hidden, false);
  assert.ok(vm.els['card-body'].textContent.includes('youtube.com'));
  assert.equal(vm.posted.length, 0);
});
