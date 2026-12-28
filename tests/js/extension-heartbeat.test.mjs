import test from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const read = (p) => readFileSync(resolve(ROOT, p), 'utf8');

// A fake `chrome` that records every native port, alarm and alarm listener the extension makes.
function makeFakeChrome(ports, alarms, alarmListeners) {
  const noop = { addListener() {} };
  return {
    runtime: {
      connectNative(name) {
        const port = {
          name, sent: [], messageListeners: [], disconnectListeners: [],
          postMessage(m) { port.sent.push(m); },
          onMessage: { addListener: (f) => port.messageListeners.push(f) },
          onDisconnect: { addListener: (f) => port.disconnectListeners.push(f) },
          drop() { port.disconnectListeners.forEach((f) => f()); },
        };
        ports.push(port);
        return port;
      },
      getManifest: () => ({ version: '9.9.9' }),
      getURL: (p) => p, lastError: null, onMessage: noop, onStartup: noop,
    },
    extension: { isAllowedIncognitoAccess: (cb) => cb(true) },
    alarms: { create: (name, info) => alarms.push({ name, info }), onAlarm: { addListener: (f) => alarmListeners.push(f) } },
    webNavigation: { onHistoryStateUpdated: noop, onBeforeNavigate: noop },
    tabs: { onUpdated: noop, onRemoved: noop, onActivated: noop },
    windows: { onFocusChanged: noop },
    storage: { local: { get() {}, set: async () => {} } },
    declarativeNetRequest: {},
  };
}

function loadBackground() {
  let now = 1_000_000;
  let nextId = 1;
  const timers = new Map();
  const ports = [];
  const alarms = [];
  const alarmListeners = [];
  const sandbox = {
    chrome: makeFakeChrome(ports, alarms, alarmListeners), console, URL, fetch: async () => ({ ok: false }),
    Date: { now: () => now },
    setTimeout(fn, ms) { const id = nextId++; timers.set(id, { fn, at: now + ms, every: null }); return id; },
    setInterval(fn, ms) { const id = nextId++; timers.set(id, { fn, at: now + ms, every: ms }); return id; },
    clearTimeout(id) { timers.delete(id); },
    clearInterval(id) { timers.delete(id); },
  };
  const source = read('src/blocker-extension/background.js')
    .replace(/^import .*$/m, 'class AdapterRegistry { init() {} mergeRemoteManifest() {} }');
  vm.runInNewContext(source, sandbox);
  const advance = async (ms) => {
    const end = now + ms;
    for (;;) {
      let next = null;
      for (const [id, t] of timers) if (t.at <= end && (!next || t.at < next.t.at)) next = { id, t };
      if (!next) break;
      now = next.t.at;
      if (next.t.every) next.t.at += next.t.every; else timers.delete(next.id);
      next.t.fn();
      await Promise.resolve(); await Promise.resolve();
    }
    now = end;
    await Promise.resolve(); await Promise.resolve();
  };
  return { ports, alarms, alarmListeners, advance, now: () => now };
}

test('extension sends a heartbeat every 5 s and reconnects after a disconnect', async () => {
  const ext = loadBackground();
  assert.equal(ext.ports.length, 1, 'one native port opens at start');
  assert.equal(ext.ports[0].name, 'com.leko.enforcer');
  await ext.advance(0);
  assert.equal(ext.ports[0].sent.length, 1, 'one beat right after connect');
  await ext.advance(15_000);
  const sent = ext.ports[0].sent;
  assert.equal(sent.length, 4, 'a beat every 5 s');
  assert.deepEqual(sent.map((m) => m.seq), [1, 2, 3, 4]);
  assert.deepEqual(sent.slice(1).map((m) => m.sent_at - sent[0].sent_at), [5000, 10000, 15000]);
  assert.equal(sent[0].type, 'heartbeat');
  assert.equal(sent[0].extension_version, '9.9.9');
  assert.equal(sent[0].incognito_allowed, true);

  // Disconnect: beats stop, reconnect after 1 s, then 2 s, then 4 s.
  ext.ports[0].drop();
  await ext.advance(30_000 - 1);
  assert.equal(ext.ports.length, 2, 'reconnected after 1 s');
  assert.equal(ext.ports[0].sent.length, 4, 'old port got no more beats');
  ext.ports[1].drop();
  await ext.advance(1999);
  assert.equal(ext.ports.length, 2, 'second wait is 2 s');
  await ext.advance(1);
  assert.equal(ext.ports.length, 3);
  ext.ports[2].drop();
  await ext.advance(3999);
  assert.equal(ext.ports.length, 3, 'third wait is 4 s');
  await ext.advance(1);
  assert.equal(ext.ports.length, 4);

  // A good reply resets the backoff to 1 s.
  ext.ports[3].messageListeners.forEach((f) => f({ ok: true, seq: 1 }));
  ext.ports[3].drop();
  await ext.advance(1000);
  assert.equal(ext.ports.length, 5, 'backoff reset after a good reply');

  // Backoff is capped at 30 s.
  for (let i = 0; i < 8; i += 1) { ext.ports.at(-1).drop(); await ext.advance(30_000); }
  const count = ext.ports.length;
  ext.ports.at(-1).drop();
  await ext.advance(29_999);
  assert.equal(ext.ports.length, count);
  await ext.advance(1);
  assert.equal(ext.ports.length, count + 1, 'capped at 30 s');
});

test('the alarm brings the port back when no port is open', async () => {
  const ext = loadBackground();
  assert.ok(ext.alarms.some((a) => a.info.periodInMinutes === 0.5), 'half minute alarm');
  const alarm = ext.alarms.find((a) => a.name !== 'leko-v2-policy');
  ext.ports[0].drop();
  assert.equal(ext.ports.length, 1);
  ext.alarmListeners.forEach((f) => f({ name: alarm.name }));
  assert.equal(ext.ports.length, 2, 'alarm reconnects without waiting for backoff');
  ext.alarmListeners.forEach((f) => f({ name: alarm.name }));
  assert.equal(ext.ports.length, 2, 'alarm does nothing while a port is open');
  await ext.advance(10_000);
  assert.equal(ext.ports.length, 2, 'the cancelled retry does not open a second port');
});

test('manifest keeps every old permission and adds nativeMessaging and the pinned key', () => {
  const manifest = JSON.parse(read('src/blocker-extension/manifest.json'));
  for (const p of ['activeTab', 'alarms', 'declarativeNetRequest', 'storage', 'tabs', 'webNavigation', 'nativeMessaging']) {
    assert.ok(manifest.permissions.includes(p), p);
  }
  assert.equal(manifest.permissions.length, 7);
  assert.match(manifest.key, /^MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA/);
  assert.ok(manifest.host_permissions.includes('http://127.0.0.1:8765/*'));
});
