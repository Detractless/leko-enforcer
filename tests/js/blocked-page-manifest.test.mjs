import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const manifest = JSON.parse(readFileSync(resolve(ROOT, 'src/blocker-extension/manifest.json'), 'utf8'));

test('manifest documents instant block permissions', () => {
  assert.ok(manifest.permissions.includes('declarativeNetRequest'));
  assert.ok(manifest.permissions.includes('alarms'));
  assert.match(manifest.description, /declarativeNetRequest/);
  assert.match(manifest.description, /alarms/);
});

test('manifest has icons gecko id and permission notes', () => {
  assert.equal(manifest.manifest_version, 3);
  for (const size of ['16', '48', '128']) {
    const file = manifest.icons[size];
    assert.ok(file, `icon ${size} declared`);
    assert.ok(existsSync(resolve(ROOT, 'src/blocker-extension', file)), `icon ${size} exists`);
  }
  assert.ok(manifest.browser_specific_settings.gecko.id, 'firefox id present');
  assert.ok(manifest.description.includes('Host permissions cover'), 'host permissions documented');
  const resources = manifest.web_accessible_resources[0].resources;
  for (const name of ['ui/blocked.html', 'ui/blocked.css', 'ui/scenes.js',
    'ui/patrick-hand-regular.woff2', 'ui/patrick-hand-ofl.txt', 'ui/icons/*']) {
    assert.ok(resources.includes(name), `${name} is web accessible`);
  }
});
