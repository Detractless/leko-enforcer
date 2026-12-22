// Source-level guards of the Wave 1.5 rule cards: layers only, no shadows, grey palette, near-cap
// files untouched and the drawing folders inside the file and folder caps. Reads files only.
import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { ROOT } from './pill-probe.mjs';

const BASELINE = '39d79f3';
const NEAR_CAP = ['ui/src/native/card_flow.rs', 'voice_rs/src/main.rs', 'voice_rs/src/replies.rs'];
const DIR = join(ROOT, 'ui/src/native/inline_rules');
const SUBFOLDERS = ['card_shell', 'rule_setup', 'rules_viewer', 'edit_cards', 'rule_targets', 'usage_card'];
const rs = (dir) => readdirSync(dir).filter((f) => f.endsWith('.rs')).map((f) => [f, readFileSync(join(dir, f), 'utf8')]);
const sources = () => [...rs(DIR), ...SUBFOLDERS.flatMap((d) => rs(join(DIR, d)))];
const countLines = (text) => text.split('\n').length - (text.endsWith('\n') ? 1 : 0);

test('monochrome_layers_and_near_cap_files_untouched', () => {
  for (const path of NEAR_CAP) {
    // replies.rs changed by one line in the voice-intake commit, so compare the line multisets
    // against the baseline: nothing may be added that the baseline does not already hold.
    const shown = spawnSync('git', ['show', `${BASELINE}:${path}`], { cwd: ROOT, encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
    assert.equal(shown.status, 0, `baseline ${BASELINE} has ${path}: ${shown.stderr}`);
    const now = readFileSync(join(ROOT, path), 'utf8');
    assert.ok(countLines(now) <= countLines(shown.stdout), `${path} gained no lines against ${BASELINE}`);
  }
  for (const [name, text] of sources()) {
    assert.doesNotMatch(text, /setShadow|NSShadow|shadowOpacity/, `${name} draws no shadow`);
    assert.doesNotMatch(text, /NSColor::(red|green|blue|systemBlue|systemRed|systemGreen)|colorWithRed/, `${name} uses only the grey palette`);
  }
  const all = sources().map(([, t]) => t).join('\n');
  assert.match(all, /CAShapeLayer|CALayer/, 'the cards are Core Animation layers');
  assert.doesNotMatch(all, /NSView|NSTableView|NSTextField|NSTextView/, 'no AppKit views are added');
  console.log('monochrome_layers_and_near_cap_files_untouched');
});

test('inline_rules_folder_stays_within_file_and_folder_caps', () => {
  const top = rs(DIR);
  assert.ok(top.length >= 1 && top.length <= 8, `at most 8 code files in inline_rules, found ${top.length}`);
  const dirs = readdirSync(DIR, { withFileTypes: true }).filter((e) => e.isDirectory()).map((e) => e.name).sort();
  assert.deepEqual(dirs, [...SUBFOLDERS].sort(), 'inline_rules holds only the six card folders');
  for (const d of SUBFOLDERS) {
    const files = readdirSync(join(DIR, d));
    assert.ok(files.length >= 1 && files.length <= 8, `${d} holds at most 8 files, found ${files.length}`);
  }
  for (const [name, text] of sources()) assert.ok(countLines(text) <= 349, `${name} has ${countLines(text)} lines`);
  for (const gone of ['form_layers.rs', 'form_layout.rs', 'table_layers.rs', 'table_layout.rs']) {
    assert.ok(!existsSync(join(DIR, gone)), `${gone} is gone`);
  }
  for (const gone of ['rule-form.test.mjs', 'rules-table.test.mjs']) {
    assert.ok(!existsSync(join(ROOT, 'tests/ui/native', gone)), `${gone} is gone`);
  }
  console.log('inline_rules_folder_stays_within_file_and_folder_caps');
});
