// Shared runner for the native pill tests: finds the pill binary, runs its probe modes,
// starts a live pill on a scratch support folder and reads its memory footprint.
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
export const PILL = process.env.LEKO_PILL_BIN || resolve(ROOT, 'target/release/leko-pill');

export const scratch = () => mkdtempSync(join(tmpdir(), 'leko-pill-native-'));

function parseLines(stdout) {
  return stdout.trim().split('\n').filter(Boolean).map((line) => JSON.parse(line));
}

/** Runs a probe flag with one JSON value per input line and returns one report per line. */
export function probe(flag, lines, env = {}) {
  const input = lines.map((line) => (typeof line === 'string' ? line : JSON.stringify(line))).join('\n') + '\n';
  const result = spawnSync(PILL, [flag], {
    input, encoding: 'utf8', timeout: 60_000, env: { ...process.env, LEKO_PILL_SUPPORT_DIR: scratch(), ...env },
  });
  if (result.status !== 0) throw new Error(`${flag} exited ${result.status}: ${result.stderr}`);
  return parseLines(result.stdout);
}

/** Replays controller ops on a virtual clock; returns the report after each op. */
export const replay = (ops, env) => probe('--controller-probe', ops, env);

/** Renders scenes offscreen; returns pixel summaries. */
export const render = (scenes) => probe('--render-probe', scenes);

/** A pill message from leko-voice, in the exact shape the voice crate sends. */
export const state = (name, extra = {}) => ({ type: 'state', state: name, ...extra });
export const msg = (t, message) => ({ t, op: 'msg', msg: message });

/** Starts a live pill. Returns helpers to send lines, read stdout and stop it. */
export function startPill(supportDir = scratch(), extraEnv = {}) {
  const child = spawn(PILL, [], {
    stdio: ['pipe', 'pipe', 'pipe'],
    env: { ...process.env, LEKO_PILL_SUPPORT_DIR: supportDir, LEKO_PILL_NO_HOTKEYS: '1', ...extraEnv },
  });
  let stdout = '';
  let stderr = '';
  child.stdout.on('data', (chunk) => { stdout += chunk; });
  child.stderr.on('data', (chunk) => { stderr += chunk; });
  const exited = new Promise((done) => child.on('exit', (code, signal) => done({ code, signal })));
  return {
    child, supportDir, exited,
    send: (value) => child.stdin.write(`${typeof value === 'string' ? value : JSON.stringify(value)}\n`),
    output: () => stdout,
    errors: () => stderr,
    close: () => child.stdin.end(),
    kill: () => { try { child.kill('SIGKILL'); } catch { /* already gone */ } },
  };
}

export const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

/** Waits until `check()` is true or `ms` passes. Returns whether it became true. */
export async function waitFor(check, ms, step = 50) {
  const until = Date.now() + ms;
  while (Date.now() < until) {
    if (check()) return true;
    await sleep(step);
  }
  return check();
}

/** phys_footprint of one process in bytes, from the macOS footprint tool. */
export function footprintBytes(pid) {
  const out = spawnSync('footprint', ['-f', 'bytes', String(pid)], { encoding: 'utf8' }).stdout || '';
  const match = out.match(/Footprint:\s*([\d.]+)\s*(B|KB|MB|GB)/);
  if (!match) throw new Error(`no footprint for ${pid}: ${out.slice(0, 200)}`);
  const scale = { B: 1, KB: 1024, MB: 1024 ** 2, GB: 1024 ** 3 }[match[2]];
  return Number(match[1]) * scale;
}

/** Child process ids of `pid`. */
export function children(pid) {
  const out = spawnSync('pgrep', ['-P', String(pid)], { encoding: 'utf8' }).stdout || '';
  return out.split('\n').filter(Boolean).map(Number);
}

/** Files and frameworks a running process has open or mapped. */
export function openFiles(pid) {
  return spawnSync('lsof', ['-p', String(pid)], { encoding: 'utf8', maxBuffer: 16 << 20 }).stdout || '';
}
