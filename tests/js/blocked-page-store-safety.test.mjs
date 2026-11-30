import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, statSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const read = (p) => readFileSync(resolve(ROOT, p), 'utf8');

test('blocked page is offline store-safe', () => {
  const html = read('src/blocker-extension/ui/blocked.html');
  const css = read('src/blocker-extension/ui/blocked.css');
  const js = read('src/blocker-extension/ui/scenes.js');
  const font = resolve(ROOT, 'src/blocker-extension/ui/patrick-hand-regular.woff2');
  const license = read('src/blocker-extension/ui/patrick-hand-ofl.txt');

  assert.equal(/https?:\/\/(?!www\.w3\.org\/2000\/svg)/.test(html), false, 'no remote URL in page');
  assert.equal(/https?:\/\//.test(css), false, 'no remote URL in stylesheet');
  assert.equal(/https?:\/\/(?!www\.w3\.org\/2000\/svg)/.test(js), false, 'no remote URL in scene script');
  assert.equal(html.includes('innerHTML'), false);
  assert.equal(js.includes('innerHTML'), false);
  assert.ok(statSync(font).size > 1000, 'bundled font has bytes');
  assert.ok(license.includes('SIL OPEN FONT LICENSE'), 'bundled license is present');
  assert.ok(css.includes('prefers-color-scheme'), 'automatic theme support');
  assert.ok(css.includes('prefers-reduced-motion'), 'reduced motion support');
  assert.ok(js.includes('document.hidden'), 'hidden tab pause');
});
