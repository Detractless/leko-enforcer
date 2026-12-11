// AC-001 and AC-002: the native pill has no WebView, starts no WebKit helper and stays small.
import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { resolve } from 'node:path';
import { PILL, ROOT, children, footprintBytes, openFiles, sleep, startPill, waitFor } from '../pill-probe.mjs';

const MB = 1024 * 1024;
const twentyLines = Array.from({ length: 20 }, (_, i) => `Line ${i + 1}: the pill keeps every reply short and readable.`).join('\n');

test('the pill starts with no WebView and no WebKit helpers', async () => {
  const cargo = readFileSync(resolve(ROOT, 'ui/Cargo.toml'), 'utf8');
  assert.doesNotMatch(cargo, /^\s*(wry|tao)\s*=/m, 'ui/Cargo.toml must not depend on wry or tao');
  assert.ok(!existsSync(resolve(ROOT, 'ui/src/web')), 'the web pill files are gone');
  const links = spawnSync('otool', ['-L', PILL], { encoding: 'utf8' }).stdout;
  assert.match(links, /AppKit\.framework/, 'the pill links AppKit');
  assert.match(links, /QuartzCore\.framework/, 'the pill draws with Core Animation');
  assert.doesNotMatch(links, /WebKit/i, 'the pill links no WebKit framework');

  const pill = startPill();
  try {
    assert.ok(await waitFor(() => pill.output().includes('"check"'), 5000), `the pill says check on start: ${pill.errors()}`);
    await sleep(1500);
    assert.deepEqual(children(pill.child.pid), [], 'the pill starts no helper process');
    assert.doesNotMatch(openFiles(pill.child.pid), /WebKit\.framework/, 'WebKit is never loaded');
  } finally {
    pill.close();
    await Promise.race([pill.exited, sleep(3000)]);
    pill.kill();
  }
});

test('idle memory stays at or under 12 MB and returns after a reply card', async () => {
  const pill = startPill();
  try {
    assert.ok(await waitFor(() => pill.output().includes('"check"'), 5000), 'the pill started');
    await sleep(10_000);
    const idle = footprintBytes(pill.child.pid);
    assert.deepEqual(children(pill.child.pid), [], 'no child process adds memory');
    assert.ok(idle <= 12 * MB, `idle footprint ${(idle / MB).toFixed(1)} MB must be at most 12 MB`);

    // Ten reply cards of 20 lines: each opens, finishes and is dismissed.
    for (let i = 0; i < 10; i += 1) {
      pill.send({ type: 'state', state: 'speaking' });
      pill.send({ type: 'reply_card', text: `Card ${i + 1}\n${twentyLines}`, duration_ms: 300 });
      await sleep(450);
      pill.send({ type: 'state', state: 'idle' });
      await sleep(150);
      pill.send({ type: 'card_dismiss' });
      await sleep(400);
    }
    await sleep(2000);
    const after = footprintBytes(pill.child.pid);
    assert.ok(after <= 14 * MB, `footprint after 10 cards ${(after / MB).toFixed(1)} MB must be at most 14 MB`);
    console.log(`# footprint idle ${(idle / MB).toFixed(2)} MB, after 10 cards ${(after / MB).toFixed(2)} MB`);
  } finally {
    pill.close();
    await Promise.race([pill.exited, sleep(3000)]);
    pill.kill();
  }
});
