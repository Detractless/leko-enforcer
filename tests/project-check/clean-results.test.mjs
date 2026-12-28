// Reads the clean-up results page and holds it to its three promises: every finding of the first
// scan has an end state, no changed file is a protected path, and the scan afterwards shows
// nothing the first scan did not have.
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const PAGE = 'docs/refactor/clean-pass-2026-12.md';
const BEFORE = 'docs/refactor/scan-before-2026-12-27.md';
const AFTER = 'docs/refactor/scan-after-2026-12-28.md';
const read = (path) => readFileSync(resolve(ROOT, path), 'utf8');

/** Finding id to finding key for a scan report. A finding in the top-10 list shows twice. */
function findings(report) {
  const found = new Map();
  for (const line of read(report).split('\n')) {
    const row = /^- ([A-Z]{3}-\d{3}) \| .* \| key: (.+)$/.exec(line.trim());
    if (row) found.set(row[1], row[2]);
  }
  return found;
}

/** The lines of the page section that starts with `heading`. */
function section(heading) {
  const rest = read(PAGE).split(`\n${heading}\n`)[1];
  assert.ok(rest, `the page has the section ${heading}`);
  return rest.split('\n## ')[0].split('\n');
}

/** The rows of the findings table. */
function findingRows() {
  return section('## Findings')
    .filter((line) => /^\| [A-Z]{3}-\d{3} \|/.test(line))
    .map((line) => {
      const [id, where, result, reason] = line.split('|').slice(1, 5).map((cell) => cell.trim());
      return { id, where, result, reason };
    });
}

/** The number the page's summary gives for `word`. */
function summary(word) {
  const line = new RegExp(`^- ${word}: (\\d+)$`, 'm').exec(read(PAGE));
  assert.ok(line, `the page's summary has a line for ${word}`);
  return Number(line[1]);
}

/** The files `git` says differ between two commits, or null when this copy lacks the commits. */
function changedBetween(base, end) {
  const run = spawnSync('git', ['diff', '--name-only', '--no-renames', base, end], { cwd: ROOT, encoding: 'utf8' });
  return run.status === 0 ? run.stdout.split('\n').filter(Boolean) : null;
}

test('every one of the 195 findings is marked fixed or left with a reason', () => {
  const before = findings(BEFORE);
  const after = new Set(findings(AFTER).values());
  const rows = findingRows();
  assert.equal(before.size, 195, 'the first scan found 195');
  assert.deepEqual(rows.map((row) => row.id).sort(), [...before.keys()].sort(), 'one row per finding, none twice');
  for (const row of rows) {
    const stillFound = after.has(before.get(row.id));
    if (row.result === 'fixed') {
      assert.ok(!stillFound, `${row.id} is marked fixed but the scan after still shows it`);
      assert.match(row.reason, /^batch(es)? \d/, `${row.id} names the batch that fixed it`);
    } else {
      assert.equal(row.result, 'left', `${row.id} has the end state "${row.result}"`);
      assert.ok(row.reason.length >= 12, `${row.id} is left with no plain reason`);
      // The scan after leaves the protected paths out, so only their findings may drop out unfixed.
      assert.ok(stillFound || row.reason.startsWith('protected path'), `${row.id} left the scan with no fix`);
    }
  }
  const fixed = rows.filter((row) => row.result === 'fixed').length;
  assert.deepEqual([summary('found'), summary('fixed'), summary('left')], [195, fixed, 195 - fixed]);
});

test('no changed file on the results page is a protected path', (t) => {
  const protectedPaths = JSON.parse(read('.agent/refactor/exclusions.json')).exclude.map((entry) => entry.path);
  const listed = section('## Files the clean-up changed')
    .map((line) => /^- (\S+) \((changed|added|removed)\)$/.exec(line))
    .filter(Boolean)
    .map((row) => row[1]);
  assert.ok(listed.length >= 50, `the page lists the changed files (${listed.length})`);
  for (const file of listed) {
    const hit = protectedPaths.find((path) => file === path || file.startsWith(`${path}/`));
    assert.equal(hit, undefined, `${file} is under the protected path ${hit}`);
  }
  // The page names the two commits the clean-up lies between. Where this copy holds them, the
  // list must be the whole difference, so a changed protected file cannot be left off the page.
  const commits = /^- clean-up commits: after ([0-9a-f]{7,40}), up to ([0-9a-f]{7,40})$/m.exec(read(PAGE));
  assert.ok(commits, 'the page names the commits before and after the clean-up');
  const real = changedBetween(commits[1], commits[2]);
  if (real === null) {
    t.diagnostic('this copy does not hold the clean-up commits; the list was checked against the protected paths only');
    return;
  }
  assert.deepEqual([...listed].sort(), real.sort(), 'the page lists every file the clean-up changed');
});

test('the results page shows 0 new findings after the clean-up', () => {
  const before = new Set(findings(BEFORE).values());
  const after = findings(AFTER);
  assert.ok(after.size > 0, 'the scan after the clean-up is on file');
  const fresh = [...after].filter(([, key]) => !before.has(key)).map(([id, key]) => `${id} ${key}`);
  assert.deepEqual(fresh, [], 'a finding the first scan did not have');
  assert.equal(summary('new'), 0);
});
