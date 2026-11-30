import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const read = (p) => readFileSync(resolve(ROOT, p), 'utf8');
const background = read('src/blocker-extension/background.js');
const manifest = JSON.parse(read('src/blocker-extension/manifest.json'));

test('policy sync caches active domains and refreshes on change', () => {
  assert.ok(background.includes('chrome.storage.local.set({ "leko-v2-policy": next })'));
  assert.ok(background.includes('/api/policy-version'));
  assert.ok(background.includes('connectPolicyStream'));
  for (const hook of ['chrome.runtime.onStartup', 'chrome.webNavigation.onBeforeNavigate',
    'chrome.tabs.onActivated', 'chrome.windows.onFocusChanged']) {
    assert.ok(background.includes(hook), hook);
  }
});

test('dynamic rules block domains before page evaluation', () => {
  assert.ok(manifest.permissions.includes('declarativeNetRequest'));
  assert.ok(background.includes('chrome.declarativeNetRequest.updateDynamicRules'));
  assert.ok(background.includes('chrome.runtime.getURL("ui/blocked.html")'));
  assert.ok(!background.includes('document_idle'));
});

test('background worker sends handoff on instant dnr block', () => {
  assert.ok(background.includes('/api/block-handoff'));
  assert.ok(background.includes('maybeHandoff(details.url)'));
  assert.ok(background.includes('now - lastHandoffAt < 3000'));
});

test('allow only rules use priority one catch all and priority two allows', () => {
  assert.ok(background.includes('policy.allow_only'));
  assert.ok(background.includes('priority: 1'));
  assert.ok(background.includes('priority: 2'));
  assert.ok(background.includes('excludedRequestDomains: EXCLUDED_DOMAINS'));
  assert.ok(background.includes('"localhost"'));
});

test('pass grant unblocks without chrome restart', () => {
  assert.ok(background.includes('chrome.alarms.create("leko-v2-policy"'));
  assert.ok(manifest.permissions.includes('alarms'));
  assert.ok(background.includes('removeRuleIds: current.map((rule) => rule.id)'));
  assert.ok(background.includes('decisionCache.clear()'));
  assert.ok(!background.includes('chrome.runtime.reload'));
});
