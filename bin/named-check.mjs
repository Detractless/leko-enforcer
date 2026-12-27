#!/usr/bin/env node
// The project's one named check, started by `npm test`: it builds the test pill and CLI, runs
// every off-screen Node test, then the Rust tests of every program. Everything builds into
// target/ladder, so the installed programs are never replaced and never started.
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readdirSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
/** The on-screen pill tests open real windows, so this check never runs a file from here. */
export const ON_SCREEN = 'tests/ui/native';
/** Where every build of this check goes. */
export const BUILD_DIR = 'target/ladder';
// The file names `node --test` takes as tests.
const NODE_TEST_NAME = /(\.test\.mjs$|^test-.*\.mjs$)/;

/** Every off-screen Node test file under tests/, as project-relative paths in a fixed order. */
export function nodeTestFiles(root = ROOT) {
  const walk = (dir) => readdirSync(dir, { withFileTypes: true })
    // A link to another test file is skipped, so no suite runs twice.
    .filter((entry) => !entry.isSymbolicLink())
    .flatMap((entry) => {
      const path = join(dir, entry.name);
      if (entry.isDirectory()) return relative(root, path) === ON_SCREEN ? [] : walk(path);
      return NODE_TEST_NAME.test(entry.name) ? [relative(root, path)] : [];
    });
  return walk(join(root, 'tests')).sort();
}

/** The setting that names a lab copy of the real GLiDE model (never the installed one). */
export const LAB_MODEL_ENV = 'LEKO_GLIDE_Q8_GATES_DIR';
const NO_LAB = `needs a lab copy of the real GLiDE model; set ${LAB_MODEL_ENV} to run it`;
/** The Rust tests that read real model files. Without a lab folder they are left out, by name. */
export const NEEDS_LAB_MODEL = [
  { test: 'q8_gates::self_contained::', tests: 5, reason: NO_LAB },
  { test: 'pack_q8_checks_its_arguments_and_packs_the_same_bytes_twice', tests: 1, reason: NO_LAB },
  { test: 'a_failed_pack_leaves_no_partial_q8_file', tests: 1, reason: NO_LAB },
  { test: 'pack_q8_refuses_the_live_model_folder', tests: 1, reason: NO_LAB },
  { test: 'the_fp16_path_keeps_its_parity', tests: 1, reason: NO_LAB },
];

/** Set to 1 on a quiet Mac on mains power to run the wall-clock speed limits too. */
export const SPEED_ENV = 'LEKO_SPEED_LIMITS';
const BUSY = `a wall-clock speed limit on the real model, which a busy Mac or battery power fails; set ${SPEED_ENV}=1 to run it`;
/** The Rust tests that fail on a busy Mac with no change in the code. */
export const NEEDS_QUIET_MAC = [
  { test: 'benchmark_runner_emits_rss_load_and_ep_latencies', tests: 1, reason: BUSY },
  { test: 'facts_blob_website_and_custom_rule_latency_stays_under_bound', tests: 1, reason: BUSY },
];

/** The tests this run leaves out: none when a lab folder is named and the speed limits are asked for. */
export function leftOut(env = process.env) {
  return [...(env[LAB_MODEL_ENV] ? [] : NEEDS_LAB_MODEL), ...(env[SPEED_ENV] ? [] : NEEDS_QUIET_MAC)];
}

/** The steps of the check in order; each is one command that must end with exit code 0. */
export function steps(root = ROOT, env = process.env) {
  const skips = leftOut(env).flatMap((item) => ['--skip', item.test]);
  return [
    { name: 'build the test pill and CLI', command: 'cargo', args: ['build', '--locked', '-p', 'leko-pill', '-p', 'leko-cli'] },
    { name: 'off-screen Node tests', command: process.execPath, args: ['--test', ...nodeTestFiles(root)] },
    { name: 'Rust tests of every program', command: 'cargo', args: ['test', '--locked', '--workspace', '--no-fail-fast', ...(skips.length ? ['--', ...skips] : [])] },
  ];
}

/** The environment of the cargo steps: the side build folder and the usual build settings. */
export function checkEnv(env = process.env) {
  return {
    ...env,
    PATH: `${join(homedir(), '.cargo/bin')}:${env.PATH || ''}`,
    CARGO_TARGET_DIR: BUILD_DIR,
    CARGO_BUILD_JOBS: env.CARGO_BUILD_JOBS || '2',
    CARGO_PROFILE_DEV_DEBUG: '0',
    CARGO_INCREMENTAL: '0',
  };
}

/** The Node tests also get the test builds and scratch settings, so no probe reads live data. */
export function nodeEnv(root = ROOT, env = process.env) {
  const scratch = mkdtempSync(join(tmpdir(), 'leko-named-check-'));
  return {
    ...checkEnv(env),
    LEKO_PILL_BIN: resolve(root, BUILD_DIR, 'debug/leko-pill'),
    LEKO_BIN: resolve(root, BUILD_DIR, 'debug/leko'),
    LEKO_PILL_CONFIG_DIR: scratch,
    LEKO_DIALOGUE_FILE: join(scratch, 'dialogue.json'),
  };
}

function run() {
  for (const step of steps()) {
    console.log(`\n== ${step.name}`);
    const env = step.command === 'cargo' ? checkEnv() : nodeEnv();
    const result = spawnSync(step.command, step.args, { cwd: ROOT, env, stdio: 'inherit' });
    if (result.status !== 0) {
      console.error(`\nnamed check FAILED at: ${step.name}`);
      process.exit(result.status || 1);
    }
  }
  for (const item of leftOut()) console.log(`left out: ${item.test} (${item.tests} tests): ${item.reason}`);
  console.log('\nnamed check passed');
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) run();
