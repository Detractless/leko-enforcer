import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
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
  for (const hook of ['chrome.webNavigation.onBeforeNavigate',
    'chrome.tabs.onActivated', 'chrome.windows.onFocusChanged']) {
    assert.ok(background.includes(hook), hook);
  }
});

test('dynamic rules block domains before page evaluation', () => {
  assert.ok(manifest.permissions.includes('declarativeNetRequest'));
  assert.ok(background.includes('chrome.declarativeNetRequest.updateDynamicRules'));
  assert.ok(!background.includes('redirectUrl'), 'Chrome rejects redirectUrl in a rule action');
  assert.ok(!background.includes('document_idle'));
});

// Runs the worker with a fake Chrome: on start it fetches the policy without waiting for onStartup,
// installs rules in the shape Chrome accepts, and moves an open tab on a blocked site.
test('a fresh worker installs valid block rules and moves open tabs on a blocked site', async () => {
  const policy = { version: 'v2-1-1-0-false-0', allow_only: null, allowed: [],
    blocked: [{ domain: 'netflix.com', rule_id: 'r9', rule_title: 'No_TV', mechanic: 'schedule' }] };
  const installed = [], moved = [], noop = { addListener() {} };
  const chrome = {
    runtime: { connectNative: () => { throw new Error('no host'); }, getManifest: () => ({ version: '1' }),
      getURL: (p) => `chrome-extension://leko/${p}`, onMessage: noop, onStartup: noop },
    extension: { isAllowedIncognitoAccess: (cb) => cb(true) },
    alarms: { create() {}, onAlarm: noop },
    webNavigation: { onHistoryStateUpdated: noop, onBeforeNavigate: noop },
    tabs: { onUpdated: noop, onRemoved: noop, onActivated: noop,
      query: async () => [{ id: 1, url: 'https://www.netflix.com/browse' }, { id: 2, url: 'https://docs.example/a' }],
      update: async (id, info) => { moved.push([id, info.url]); } },
    windows: { onFocusChanged: noop },
    storage: { local: { get: (key, cb) => cb({}), set: async () => {} } },
    declarativeNetRequest: { getDynamicRules: async () => [{ id: 7 }],
      updateDynamicRules: async (change) => { installed.push(change); } },
  };
  const fetch = async (url) => ({ ok: !url.endsWith('/policy-events'),
    json: async () => (url.endsWith('/policy-version') ? { version: policy.version } : policy) });
  const source = background.replace(/^import .*$/m, 'class AdapterRegistry { init() {} mergeRemoteManifest() {} }');
  vm.runInNewContext(source, { chrome, fetch, console, URL, Date, setTimeout() {}, clearTimeout() {}, setInterval() {}, clearInterval() {} });
  for (let i = 0; i < 20 && !moved.length; i++) await new Promise((done) => setImmediate(done));

  assert.equal(installed.length, 1, 'the rules are installed on start');
  const change = JSON.parse(JSON.stringify(installed[0])); // plain objects from the worker's realm
  assert.deepEqual(change.removeRuleIds, [7]);
  const [rule] = change.addRules;
  assert.deepEqual(rule.action, { type: 'redirect', redirect: { extensionPath: '/ui/blocked.html' } });
  assert.deepEqual(rule.condition.requestDomains, ['netflix.com']);
  assert.deepEqual(moved, [[1, 'chrome-extension://leko/ui/blocked.html']], 'only the Netflix tab moves');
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
