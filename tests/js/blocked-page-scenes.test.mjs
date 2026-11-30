import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const read = (p) => readFileSync(resolve(ROOT, p), 'utf8');
const html = read('src/blocker-extension/ui/blocked.html');
const js = read('src/blocker-extension/ui/scenes.js');
const content = read('src/blocker-extension/content.js');

test('climber loops below the gap and keeps exact caption', () => {
  assert.ok(html.includes('id="climb-svg"'));
  assert.ok(html.includes('id="cliff-mass"'));
  assert.ok(html.includes('id="summit-mask"'));
  assert.ok(html.includes('You can\'t see the whole climb.'));
  assert.ok(html.includes('However, you can choose your next step.'));
  assert.ok(js.includes('MOVE_MS = 1950'));
  assert.ok(js.includes('renderClimb'));
});

test('gardener scene keeps weeds untouched and exact caption', () => {
  assert.ok(html.includes('id="garden-sun"'));
  assert.ok(html.includes('id="focus-spotlight"'));
  assert.ok(html.includes('id="flower-valley"'));
  assert.ok(html.includes('id="garden-drops"'));
  assert.ok(html.includes('Attention is water.'));
  assert.ok(html.includes('Give it to what you want to grow.'));
  assert.ok(js.includes('vine-climb'));
  assert.ok(js.includes('weed-tuft'));
  assert.ok(js.includes('renderGarden'));
});

test('one scene per block with no buttons branding or duplicate pill', () => {
  assert.equal(html.includes('<button'), false);
  assert.equal(/leko[- ]pill/i.test(html), false);
  assert.equal(/reply[- ]card/i.test(html), false);
  assert.ok(js.includes('localStorage.getItem'));
  assert.ok(js.includes('Math.random()'));
});

test('block verdict opens the local page once', () => {
  assert.ok(content.includes('chrome.runtime.getURL("ui/blocked.html")'));
  assert.ok(content.includes('BLOCK_PAGE_COOLDOWN_MS = 3000'));
  assert.equal((content.match(/openBlockedPage\(\)/g) || []).length >= 3, true);
});

test('scenes match the finalized mockup markup and motion', () => {
  assert.ok(html.includes('viewBox="-85 -242 195 366"'));
  assert.ok(html.includes('viewBox="-148 -242 320 366"'));
  assert.ok(js.includes('createElementNS(ns, tag)'));
  assert.ok(js.includes('document.hidden'));
  assert.ok(js.includes('prefers-reduced-motion'));
});
