// Shared runner for the native pill tests: finds the pill binary, runs its probe modes,
// starts a live pill on a scratch support folder and reads its memory footprint.
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { builtProgram } from '../built-program.mjs';

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
export const PILL = builtProgram('leko-pill', 'LEKO_PILL_BIN');

/** The newest change time under `dir`, with the file it belongs to. */
function newestIn(dir, best = { at: 0, path: '' }) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) newestIn(path, best);
    else if (statSync(path).mtimeMs > best.at) Object.assign(best, { at: statSync(path).mtimeMs, path });
  }
  return best;
}

// A pill built before the last change to its code shows an old look. Refuse to test it.
if (existsSync(PILL)) {
  const newest = newestIn(resolve(ROOT, 'ui/src'));
  if (statSync(PILL).mtimeMs < newest.at) {
    throw new Error(`${PILL} is older than ${newest.path}. Build it again first: CARGO_TARGET_DIR=target/ladder cargo build --locked -p leko-pill`);
  }
}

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
    if (await check()) return true;
    await sleep(step);
  }
  return await check();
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

/** Starts a live pill with the LEKO_PILL_DEBUG test hooks turned on. */
export const startDebugPill = (supportDir, env = {}) => startPill(supportDir, { LEKO_PILL_DEBUG: '1', ...env });

/** Lines the pill printed, parsed; non-JSON lines are skipped. */
export function outputLines(pill) {
  return pill.output().split('\n').flatMap((line) => { try { return [JSON.parse(line)]; } catch { return []; } });
}

/** Sends one debug command and waits for its JSON reply. */
export async function debug(pill, command) {
  const seen = outputLines(pill).filter((l) => l.debug === command.debug).length;
  pill.send(command);
  const ok = await waitFor(() => outputLines(pill).filter((l) => l.debug === command.debug).length > seen, 5000, 20);
  if (!ok) throw new Error(`no reply to ${JSON.stringify(command)}: ${pill.errors().slice(-400)}`);
  return outputLines(pill).filter((l) => l.debug === command.debug).at(-1);
}

/**
 * Renders the real on-screen layer tree and returns its pixels. `at(x, y)` reads the
 * pixel under a global top-left point as [r, g, b, a] (premultiplied, row 0 on top).
 */
export async function snapshot(pill) {
  const path = join(pill.supportDir, `shot-${Date.now()}.rgba`);
  let info = await debug(pill, { debug: 'snapshot', path });
  // A list that is still opening or folding is given time to stop, so the picture is the settled bar.
  for (let i = 0; i < 40 && info.menu.moving; i += 1) { await sleep(20); info = await debug(pill, { debug: 'snapshot', path }); }
  const buf = readFileSync(path);
  const scale = info.width / info.win[2];
  const at = (x, y) => {
    const px = Math.floor((x - info.win[0]) * scale);
    const py = Math.floor((y - info.win[1]) * scale);
    if (px < 0 || py < 0 || px >= info.width || py >= info.height) return [0, 0, 0, 0];
    const i = (py * info.width + px) * 4;
    return [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]];
  };
  return { ...info, buf, scale, at };
}

/** Center of the pixels inside rect `r` (global points) that pass `keep([r,g,b,a])`, and their count. */
export function centroid(shot, r, keep) {
  let sx = 0; let sy = 0; let n = 0;
  for (let y = r[1]; y < r[1] + r[3]; y += 0.5) {
    for (let x = r[0]; x < r[0] + r[2]; x += 0.5) {
      if (keep(shot.at(x, y))) { sx += x; sy += y; n += 1; }
    }
  }
  return n ? { x: sx / n, y: sy / n, n } : { x: NaN, y: NaN, n: 0 };
}

/** Runs `body(pill)` against a started debug pill (optional settings file), then shuts it down. */
export async function withDebugPill(body, config) {
  const dir = scratch();
  if (config) writeFileSync(join(dir, 'pill-config.json'), JSON.stringify({ anchor: 'bottom-center', quietTimer: false, ...config }));
  const pill = startDebugPill(dir);
  try {
    if (!(await waitFor(() => pill.output().includes('"check"'), 5000))) throw new Error(`pill did not start: ${pill.errors()}`);
    await sleep(300);
    return await body(pill);
  } finally {
    pill.close();
    await Promise.race([pill.exited, sleep(3000)]);
    pill.kill();
    // Snapshots are large: leave none behind in the temp folder.
    rmSync(dir, { recursive: true, force: true });
  }
}

/**
 * Moves the pill near the bottom or top edge of its screen and returns the new slot: its top 20 pt
 * under the screen top, or its foot 20 pt above the screen foot. `lift` raises the bottom spot.
 */
export async function place(pill, where, lift = 0) {
  const { visible: v, slot } = await snapshot(pill);
  const y = where === 'top' ? v[1] + 20 : v[1] + v[3] - 20 - slot[3] - lift;
  await debug(pill, { debug: 'slot', x: Math.round(v[0] + v[2] / 2 - 80), y });
  return (await snapshot(pill)).slot;
}

/** Point center of a rect. */
export const mid = (r) => ({ x: r[0] + r[2] / 2, y: r[1] + r[3] / 2 });

/** True when rect `a` lies inside rect `b`. */
export const inside = (a, b) => a[0] >= b[0] && a[1] >= b[1] && a[0] + a[2] <= b[0] + b[2] && a[1] + a[3] <= b[1] + b[3];

/** Actions the pill wrote to the voice since line index `from` of its output. */
export const actionsFrom = (pill, from = 0) => outputLines(pill).filter((l) => l.action).slice(from).map((l) => l.action);
export const actionCount = (pill) => outputLines(pill).filter((l) => l.action).length;

/** A real left click at a global point: move, press, release. Returns the press reply. */
export async function click(pill, p, holdMs = 0) {
  await debug(pill, { debug: 'mouse', kind: 'moved', ...p });
  const down = await debug(pill, { debug: 'mouse', kind: 'down', ...p });
  if (holdMs) await sleep(holdMs);
  await debug(pill, { debug: 'mouse', kind: 'up', ...p });
  return down;
}

/** Hands the live pill one reply card the way leko-voice does, then waits for it to settle. */
export async function reply(pill, text, query, { duration_ms = 200, settle = 900, thinking = true } = {}) {
  if (thinking) pill.send(state('thinking', { query }));
  pill.send(state('speaking', { duration_ms }));
  pill.send({ type: 'reply_card', text, query, duration_ms });
  await sleep(settle);
  pill.send(state('idle'));
  // The pill now shrinks to rest as soon as speech ends, with the card still open; wait for
  // that ease to finish so the snapshot is the settled spot.
  await sleep(500);
  return snapshot(pill);
}

/** Geometry of the message bar's top strip and its open list, in global points from a snapshot.
 *  The closed bar is 76 pt (32 strip + 44 typing line) at x 12..360; `rows` is how many list rows are open,
 *  or 'settings' for the Settings page: one 183 pt bar with a title row, Voice, Time style, Models, a line, Exit and no typing line.
 *  A number `n` of rows (one more row for `n > 1`) is the model list; `{ models: n }` is the Models page with n models: a line
 *  after the first, then a line and the "Add model" row, which is row n (at most 8 rows show at once). */
export function corner(s, rows = 0) {
  const [cx, cy, cw, ch] = s.card;
  const models = rows && typeof rows === 'object' ? rows.models : 0;
  // `{ one: 'model' }` is a model's own page: its height grows with its facts, so it comes from the snapshot's own `top_h`.
  const one = rows && typeof rows === 'object' ? rows.one : '';
  const page = one ? s.menu.top_h + 44 : rows === 'settings' ? 183 : models ? 46 + Math.min(models + 1, 8) * 32 + 18 : 0;
  const grow = rows === 'settings' ? 107 : models || one ? page - 76 : rows ? rows * 32 + 9 : 0;
  // Settings: Voice (0) at 36, Time style (1) at 68, Models (2) at 100, a 9 pt line, Exit (3) at 141. Models page: rows 32 pt apart, a line after row 0 and one before "Add model".
  const rowTop = (i) => (models ? 36 + 32 * i + (i > 0 ? 9 : 0) + (i >= models ? 9 : 0) : [36, 68, 100, 141][i] ?? 141 + 41 * (i - 3));
  const top = cy + ch - 76 - grow;
  const cap = { x: cx + 12, y: top, w: 348, h: 32 };
  return {
    // `barPt` is an empty spot of the top row: on the closed bar a hold there opens the settings look and a
    // right-click opens nothing; on a page a click there does nothing and a hold shuts every page. `backPt` is
    // the back arrow: a click steps back one page (from Settings it shuts the page). Row 0 is
    // Voice, row 1 is Time style, row 2 is Models and row 3 is Exit (the line before Exit is no row).
    cap, modelPt: { x: cap.x + 45, y: top + 16 }, backPt: { x: cap.x + 12, y: top + 16 }, barPt: { x: cap.x + 250, y: top + 16 },
    rowPt: (i) => ({ x: cap.x + 174, y: top + rowTop(i) + 16 }),
    rowRect: (i) => [cap.x + 5, top + rowTop(i), 338, 32],
  };
}

/** A real hold on the bar at a global point, all the way round: it opens the menu. Returns the settled snapshot. */
export async function openMenu(pill, p) {
  await debug(pill, { debug: 'mouse', kind: 'moved', ...p });
  await debug(pill, { debug: 'mouse', kind: 'down', ...p });
  await sleep(1000);
  await debug(pill, { debug: 'mouse', kind: 'up', ...p });
  await sleep(300);
  return snapshot(pill);
}

/** A real right-click at a global point: on a model row it opens that model's page, anywhere else nothing. Returns the settled snapshot. */
export async function rightClick(pill, p) {
  await debug(pill, { debug: 'mouse', kind: 'moved', ...p });
  await debug(pill, { debug: 'mouse', kind: 'right', ...p });
  await sleep(300);
  return snapshot(pill);
}

/** Closes the card the way a user does: the menu, then its Exit row. Returns the snapshot of the page Exit was pressed on. */
export async function closeByMenu(pill) {
  const open = await openMenu(pill, corner(await snapshot(pill)).barPt);
  await click(pill, corner(open, 'settings').rowPt(3));
  return open;
}
