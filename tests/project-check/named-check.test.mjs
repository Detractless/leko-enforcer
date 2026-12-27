// Checks the project's own check: what `npm test` runs, what it must never run, and the
// rules a clean-up has to keep (protected paths left out of the scan, layout caps).
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { BUILD_DIR, LAB_MODEL_ENV, NEEDS_LAB_MODEL, NEEDS_QUIET_MAC, ON_SCREEN, ROOT, SPEED_ENV, checkEnv, leftOut, nodeEnv, nodeTestFiles, steps } from '../../bin/named-check.mjs';
import { builtProgram } from '../ui/built-program.mjs';

const HERE = relative(ROOT, fileURLToPath(import.meta.url));
const read = (path) => readFileSync(resolve(ROOT, path), 'utf8');

/** Every file under `dir` (project-relative), links skipped. */
function filesUnder(dir) {
  return readdirSync(resolve(ROOT, dir), { withFileTypes: true })
    .filter((entry) => !entry.isSymbolicLink())
    .flatMap((entry) => (entry.isDirectory() ? filesUnder(join(dir, entry.name)) : [join(dir, entry.name)]));
}

test('the named check runs no on-screen test file', () => {
  assert.equal(JSON.parse(read('package.json')).scripts.test, 'node bin/named-check.mjs');
  const onScreen = filesUnder(ON_SCREEN).filter((file) => file.endsWith('.test.mjs'));
  assert.ok(onScreen.length > 0, 'the on-screen folder still holds the on-screen tests');
  const picked = nodeTestFiles();
  assert.deepEqual(picked.filter((file) => file.startsWith(`${ON_SCREEN}/`)), []);
  for (const step of steps()) {
    for (const arg of step.args) assert.ok(!arg.includes(ON_SCREEN) && !arg.includes('run-ui-tests'), `${step.name}: ${arg}`);
  }
});

test('no test file calls the removed Python voice program', () => {
  // The Python voice program left the project on 2026-12-02. A test that still starts it
  // can only fail with "No module named 'voice'".
  const marks = ['python' + '-runner', 'runPython', 'talk' + '-venv', 'voice-script' + '-fixtures', 'onset-detector' + '-scripts'];
  const offenders = filesUnder('tests')
    .filter((file) => file.endsWith('.mjs') && file !== HERE)
    .filter((file) => marks.some((mark) => read(file).includes(mark)));
  assert.deepEqual(offenders, []);
  for (const gone of ['tests/voice', 'tests/audio', 'tests/python-runner.mjs']) {
    assert.equal(existsSync(resolve(ROOT, gone)), false, `${gone} is gone`);
  }
});

test('every collector test loads code that exists', () => {
  const tests = filesUnder('tests/collector').filter((file) => file.endsWith('.test.mjs'));
  assert.ok(tests.length >= 4, 'the collector tests are still there');
  let loads = 0;
  for (const file of tests) {
    const text = read(file);
    const paths = [...text.matchAll(/from\s+["'](\.[^"']+)["']/g), ...text.matchAll(/import\(\s*[`"'](\.[^`"'?$]+)/g)].map((m) => m[1]);
    for (const path of paths) {
      loads += 1;
      assert.ok(existsSync(resolve(ROOT, dirname(file), path)), `${file} loads ${path}, which does not exist`);
    }
  }
  assert.ok(loads >= 4, 'each collector test loads the code it tests');
  assert.ok(nodeTestFiles().some((file) => file.startsWith('tests/collector/')), 'the named check runs them');
});

test('the old pill tests run against the test build', () => {
  const root = mkdtempSync(join(tmpdir(), 'leko-built-program-'));
  const put = (dir, at) => {
    mkdirSync(join(root, dir), { recursive: true });
    writeFileSync(join(root, dir, 'leko-pill'), '');
    utimesSync(join(root, dir, 'leko-pill'), at, at);
    return join(root, dir, 'leko-pill');
  };
  try {
    const release = join(root, 'target/release/leko-pill');
    assert.equal(builtProgram('leko-pill', 'LEKO_PILL_BIN', root, {}), release, 'no build: the release path, so the test says "must build"');
    const older = put('target/ladder/release', 1_000);
    assert.equal(builtProgram('leko-pill', 'LEKO_PILL_BIN', root, {}), older, 'a work copy with only a test build');
    const newer = put('target/ladder/debug', 2_000);
    assert.equal(builtProgram('leko-pill', 'LEKO_PILL_BIN', root, {}), newer, 'the newer test build wins');
    assert.equal(builtProgram('leko-pill', 'LEKO_PILL_BIN', root, { LEKO_PILL_BIN: '/picked' }), '/picked', 'the environment wins');
    const installed = put('target/release', 500);
    assert.equal(builtProgram('leko-pill', 'LEKO_PILL_BIN', root, {}), installed, 'a release build is used when there is one');
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
  // No test outside the finder names the release path itself, so none skips the finder.
  const hardCoded = filesUnder('tests')
    .filter((file) => file.endsWith('.mjs') && ![HERE, 'tests/ui/built-program.mjs'].includes(file))
    .filter((file) => /resolve\([^)]*'target\/release\//.test(read(file)));
  assert.deepEqual(hardCoded, []);
  // The named check hands the Node tests the test build, never an installed program.
  const env = nodeEnv(ROOT, {});
  assert.equal(env.LEKO_PILL_BIN, resolve(ROOT, BUILD_DIR, 'debug/leko-pill'));
  assert.equal(env.LEKO_BIN, resolve(ROOT, BUILD_DIR, 'debug/leko'));
  assert.notEqual(env.LEKO_PILL_CONFIG_DIR, undefined, 'the probes get scratch settings, not the live ones');
});

test('the named check covers the Node tests and the whole Rust test run', () => {
  const all = steps();
  const rust = all.find((step) => step.command === 'cargo' && step.args[0] === 'test');
  assert.ok(rust, 'there is a Rust test step');
  assert.ok(rust.args.includes('--workspace'), 'it runs every program of the project');
  assert.ok(rust.args.includes('--locked'));
  for (const narrowing of ['-p', '--package', '--exclude', '--lib', '--test', '--bin']) {
    assert.ok(!rust.args.includes(narrowing), `the Rust step leaves nothing out (${narrowing})`);
  }
  // With a lab copy of the real model named, nothing at all is left out.
  const full = steps(ROOT, { [LAB_MODEL_ENV]: '/lab', [SPEED_ENV]: '1' }).find((step) => step.args[0] === 'test');
  assert.ok(!full.args.includes('--') && !full.args.includes('--skip'), 'a lab folder and a quiet Mac run every Rust test');
  // Without them, only the listed real-model tests are left out, each by name with a reason.
  const bare = steps(ROOT, {}).find((step) => step.args[0] === 'test');
  const afterDashes = bare.args.slice(bare.args.indexOf('--') + 1);
  assert.deepEqual(afterDashes, [...NEEDS_LAB_MODEL, ...NEEDS_QUIET_MAC].flatMap((item) => ['--skip', item.test]));
  assert.deepEqual(leftOut({}), [...NEEDS_LAB_MODEL, ...NEEDS_QUIET_MAC]);
  assert.deepEqual(leftOut({ [SPEED_ENV]: '1' }), NEEDS_LAB_MODEL);
  assert.equal(NEEDS_LAB_MODEL.reduce((sum, item) => sum + item.tests, 0), 9, 'nine real-model tests, no more');
  // The speed limits left out are exactly the tests that hold a wall-clock limit in milliseconds.
  const speedFile = read('glide/tests/benchmark_smoke.rs');
  const limits = [...speedFile.matchAll(/assert!\([^;]*_MAX_MS/g)].map((m) => speedFile.slice(0, m.index).match(/fn (\w+)\(\) \{(?![\s\S]*\nfn \w+\(\) \{)/)[1]);
  assert.deepEqual([...new Set(limits)].sort(), NEEDS_QUIET_MAC.map((item) => item.test).sort());
  for (const item of NEEDS_QUIET_MAC) assert.ok(item.reason.includes(SPEED_ENV), `${item.test} says how to run it`);
  const rustCode = filesUnder('glide').filter((file) => file.endsWith('.rs')).map((file) => [file, read(file)]);
  for (const item of NEEDS_LAB_MODEL) {
    assert.ok(item.reason.includes(LAB_MODEL_ENV), `${item.test} says how to run it`);
    // Each left-out name is a real-model test of GLiDE: its file reads the lab folder setting.
    const needle = item.test.endsWith('::') ? `mod ${item.test.split('::').at(-2)};` : `fn ${item.test}(`;
    const homes = rustCode.filter(([, text]) => text.includes(needle));
    assert.equal(homes.length, 1, `${item.test} names one place`);
    const folder = dirname(homes[0][0]);
    assert.ok(rustCode.some(([file, text]) => file.startsWith(folder) && text.includes(LAB_MODEL_ENV)), `${item.test} reads the lab folder`);
  }
  assert.equal(checkEnv({}).CARGO_TARGET_DIR, BUILD_DIR);
  assert.equal(BUILD_DIR, 'target/ladder', 'builds go to the side folder, never over the installed programs');
  // Every off-screen test file that node --test would take is in the Node step.
  const node = all.find((step) => step.args[0] === '--test');
  const expected = filesUnder('tests')
    .filter((file) => !file.startsWith(`${ON_SCREEN}/`))
    .filter((file) => /\.test\.mjs$/.test(file) || /(^|\/)test-[^/]*\.mjs$/.test(file))
    .sort();
  assert.deepEqual(node.args.slice(1), expected);
  for (const folder of ['tests/js/', 'tests/collector/', 'tests/project-check/', 'tests/ui/pill-web-look/', 'tests/ui/pill-web-input/']) {
    assert.ok(expected.some((file) => file.startsWith(folder)), `${folder} is covered`);
  }
  // The build step comes first, so the pill tests never see a pill older than its code.
  assert.deepEqual(all[0].args.slice(0, 2), ['build', '--locked']);
  assert.ok(all.indexOf(node) < all.indexOf(rust));
});

test('the scan leaves every protected path out with a reason', () => {
  const excluded = JSON.parse(read('.agent/refactor/exclusions.json')).exclude;
  // The protected repo paths are the first three bullets of that section in CLAUDE.md.
  const section = read('CLAUDE.md').split('## Protected paths')[1].split('\n## ')[0];
  const bullets = section.split('\n').filter((line) => line.startsWith('- ')).slice(0, 3);
  const protectedPaths = bullets.flatMap((line) => [...line.matchAll(/`([^`]+)`/g)].map((m) => m[1].replace(/\/$/, '')));
  assert.ok(protectedPaths.length >= 13, `CLAUDE.md names the protected paths (${protectedPaths.length})`);
  for (const path of protectedPaths) {
    const entry = excluded.find((item) => item.path === path || item.path.endsWith(`/${path}`));
    assert.ok(entry, `${path} is left out of the scan`);
    assert.ok(typeof entry.reason === 'string' && entry.reason.length >= 10, `${path} has a reason`);
    assert.equal(entry.rules, undefined, `${path} is left out for every kind of finding`);
    assert.ok(existsSync(resolve(ROOT, entry.path)), `${entry.path} exists`);
  }
});

test('the layout check passes', () => {
  const result = spawnSync('python3', ['tools/contract-runtime/check_structure.py'], { cwd: ROOT, encoding: 'utf8' });
  assert.equal(result.status, 0, `${result.stdout}${result.stderr}`);
});
