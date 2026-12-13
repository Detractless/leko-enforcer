// Source-level guards of the inline Rule Form and Rules Table: layers only, no shadows, grey palette,
// near-cap files untouched and the drawing folder inside the file and folder caps. Reads files only.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { ROOT } from './pill-probe.mjs';

const BASELINE = 'c34c0c1';
const NEAR_CAP = ['ui/src/native/card_flow.rs', 'voice_rs/src/main.rs', 'voice_rs/src/replies.rs'];
const DIR = join(ROOT, 'ui/src/native/inline_rules');
const sources = () => readdirSync(DIR).filter((f) => f.endsWith('.rs')).map((f) => [f, readFileSync(join(DIR, f), 'utf8')]);

test('monochrome_layers_and_near_cap_files_untouched', () => {
  for (const path of NEAR_CAP) {
    const shown = spawnSync('git', ['show', `${BASELINE}:${path}`], { cwd: ROOT, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
    assert.equal(shown.status, 0, `baseline ${BASELINE} has ${path}: ${shown.stderr}`);
    const before = new Map();
    for (const line of shown.stdout.split('\n')) before.set(line, (before.get(line) || 0) + 1);
    const added = [];
    for (const line of readFileSync(join(ROOT, path), 'utf8').split('\n')) {
      const left = before.get(line) || 0;
      if (left > 0) before.set(line, left - 1); else added.push(line);
    }
    assert.deepEqual(added, [], `${path} gained no lines against ${BASELINE}`);
  }
  for (const [name, text] of sources()) {
    assert.doesNotMatch(text, /setShadow|NSShadow|shadowOpacity/, `${name} draws no shadow`);
    assert.doesNotMatch(text, /NSColor::(red|green|blue|systemBlue|systemRed|systemGreen)|colorWithRed/, `${name} uses only the grey palette`);
  }
  const all = sources().map(([, t]) => t).join('\n');
  assert.match(all, /CAShapeLayer|CALayer/, 'the views are Core Animation layers');
  assert.doesNotMatch(all, /NSView|NSTableView|NSTextField/, 'no AppKit views are added');
  console.log('monochrome_layers_and_near_cap_files_untouched');
});

test('inline_rules_folder_stays_within_file_and_folder_caps', () => {
  const files = sources();
  assert.ok(files.length >= 1 && files.length <= 8, `at most 8 code files in the folder, found ${files.length}`);
  for (const [name, text] of files) {
    const lines = text.split('\n').length - (text.endsWith('\n') ? 1 : 0);
    assert.ok(lines <= 350, `${name} has ${lines} lines`);
  }
  assert.equal(readdirSync(DIR, { withFileTypes: true }).filter((e) => e.isDirectory()).length, 0, 'no nested folders');
  console.log('inline_rules_folder_stays_within_file_and_folder_caps');
});
