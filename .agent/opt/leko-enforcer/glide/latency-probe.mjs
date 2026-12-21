// Read-only speed probe for leko-enforcer glide/: drives the existing release CLI.
// Usage: node latency-probe.mjs <outdir>
import { spawn, execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';

const CLI = `${process.env.HOME}/Projects/leko-enforcer/target/release/glide-eval-cli`;
const OUT = process.argv[2] ?? '.';
const EPS = ['cpu', 'coreml'];
const COLD_REPS = 5;
const WARM_SHORT = 50;
const WARM_LONG = 30;
const BATCH_REPS = 5;
const SAMPLE_SECS = 6;

const OPTIONS = [
  ['change_state', 'Change rules'],
  ['inspect_state', 'Inspect rules'],
  ['conversation_or_help', 'Talk or explain'],
];
const INSTR = "Which broad outcome best matches the user's request?";
const SHORT_STATE = 'block youtube for one hour';
const LONG_STATE = [
  'I have a big exam on Thursday and I keep losing whole evenings to videos and feeds.',
  'Please block youtube, reddit, twitter and instagram on this laptop from six in the evening',
  'until midnight every weekday this week, but keep the university portal, the library site,',
  'google docs and my email open because I need them to study and to send drafts to my group.',
  'If I try to open one of the blocked sites, show me a short reminder about the exam instead of',
  'the page, and do not let me turn the block off from the menu bar unless I wait ten minutes.',
  'On Saturday and Sunday the block can stop at nine in the evening so I can relax a bit, and',
  'please also mute notifications from the chat apps during the same hours if that is possible.',
].join(' ');
const choice = (state) => ({ mode: 'choice', state, instructions: INSTR, options: OPTIONS });

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const now = () => Number(process.hrtime.bigint()) / 1e6;

function pct(xs, p) {
  const s = [...xs].sort((a, b) => a - b);
  if (!s.length) return null;
  const i = Math.min(s.length - 1, Math.max(0, Math.ceil((p / 100) * s.length) - 1));
  return +s[i].toFixed(2);
}
const stats = (xs) => ({ n: xs.length, median: pct(xs, 50), p95: pct(xs, 95), min: pct(xs, 0) });

function memOf(pid) {
  const rssKb = Number(execFileSync('ps', ['-o', 'rss=', '-p', String(pid)]).toString().trim());
  let footMb = null;
  try {
    const fp = execFileSync('footprint', ['-p', String(pid)], { stdio: ['ignore', 'pipe', 'ignore'] }).toString();
    const m = fp.match(/Footprint:\s*([\d.]+)\s*(KB|MB|GB)/i) ?? fp.match(/phys_footprint:\s*([\d.]+)\s*(KB|MB|GB)/i);
    if (m) footMb = +(Number(m[1]) * { KB: 1 / 1024, MB: 1, GB: 1024 }[m[2].toUpperCase()]).toFixed(1);
  } catch { /* footprint unavailable */ }
  return { rss_mb: +(rssKb / 1024).toFixed(1), footprint_mb: footMb };
}

function startCli(ep, extra = []) {
  const p = spawn(CLI, ['--ep', ep, ...extra], { stdio: ['pipe', 'pipe', 'pipe'] });
  const lines = createInterface({ input: p.stdout });
  const waiters = [];
  let stderr = '';
  p.stderr.on('data', (d) => { stderr += d; });
  lines.on('line', (l) => waiters.shift()?.(l));
  const ask = (obj) => new Promise((resolve) => {
    const t0 = now();
    waiters.push((line) => resolve({ wall: now() - t0, res: JSON.parse(line) }));
    p.stdin.write(`${JSON.stringify(obj)}\n`);
  });
  const stop = async () => { p.stdin.end(); await new Promise((r) => p.once('exit', r)); };
  return { p, ask, stop, err: () => stderr };
}

async function waitIdle(pid) {
  let last = -1;
  for (let i = 0; i < 40; i++) {
    await sleep(250);
    const { rss_mb } = memOf(pid);
    if (Math.abs(rss_mb - last) < 0.5 && i >= 4) return;
    last = rss_mb;
  }
}

async function coldRuns(ep) {
  const firstReq = [];
  const startToAnswer = { sha: [], nosha: [] };
  const idle = [];
  const active = [];
  let reported = [];
  for (let i = 0; i <= COLD_REPS; i++) {
    const c = startCli(ep);
    await waitIdle(c.p.pid);
    const idleMem = memOf(c.p.pid);
    const r = await c.ask(choice(SHORT_STATE));
    const activeMem = memOf(c.p.pid);
    await c.stop();
    if (i === 0) continue; // discard warm-up start (page cache, shader cache)
    firstReq.push(r.wall);
    reported.push(r.res.latency_ms);
    idle.push(idleMem);
    active.push(activeMem);
  }
  for (const mode of ['sha', 'nosha']) {
    for (let i = 0; i <= COLD_REPS; i++) {
      const t0 = now();
      const c = startCli(ep, mode === 'nosha' ? ['--no-sha'] : []);
      const r = await c.ask(choice(SHORT_STATE));
      const total = now() - t0 - 0;
      await c.stop();
      if (i === 0) continue;
      startToAnswer[mode].push(total);
      void r;
    }
  }
  return {
    first_request_after_idle_ms: stats(firstReq),
    first_request_forward_ms: stats(reported),
    process_start_to_first_answer_ms: { sha: stats(startToAnswer.sha), no_sha: stats(startToAnswer.nosha) },
    idle_mem: { rss_mb: stats(idle.map((m) => m.rss_mb)), footprint_mb: stats(idle.map((m) => m.footprint_mb ?? NaN)) },
    active_mem: { rss_mb: stats(active.map((m) => m.rss_mb)), footprint_mb: stats(active.map((m) => m.footprint_mb ?? NaN)) },
  };
}

async function warmRuns(ep) {
  const c = startCli(ep);
  for (let i = 0; i < 3; i++) await c.ask(choice(SHORT_STATE)); // discarded warm-ups
  const run = async (state, n) => {
    const wall = [];
    const fwd = [];
    for (let i = 0; i < n; i++) {
      const r = await c.ask(choice(state));
      wall.push(r.wall);
      fwd.push(r.res.latency_ms);
    }
    return { wall_ms: stats(wall), forward_ms: stats(fwd) };
  };
  const short = await run(SHORT_STATE, WARM_SHORT);
  await c.ask(choice(LONG_STATE)); // discard first long shape
  const long = await run(LONG_STATE, WARM_LONG);
  const items = Array.from({ length: 8 }, (_, i) => ({
    state: i % 2 ? LONG_STATE : `${SHORT_STATE} ${i}`, instructions: INSTR, options: OPTIONS,
  }));
  const batch = [];
  const seq = [];
  await c.ask({ mode: 'batch_choice', items });
  for (let i = 0; i < BATCH_REPS; i++) {
    batch.push((await c.ask({ mode: 'batch_choice', items })).wall);
    let t = 0;
    for (const it of items) t += (await c.ask({ mode: 'choice', ...it })).wall;
    seq.push(t);
  }
  const warmMem = memOf(c.p.pid);
  const sample = await sampleSoak(c, ep);
  await c.stop();
  return { short, long, batch8_ms: stats(batch), sequential8_ms: stats(seq), warm_mem: warmMem, sample_file: sample };
}

async function sampleSoak(c, ep) {
  const file = `${OUT}/sample-${ep}.txt`;
  let done = false;
  const s = spawn('sample', [String(c.p.pid), String(SAMPLE_SECS), '1', '-mayDie', '-file', file], { stdio: 'ignore' });
  s.on('exit', () => { done = true; });
  let n = 0;
  while (!done) { await c.ask(choice(n++ % 2 ? LONG_STATE : SHORT_STATE)); }
  return { file, requests_during_sample: n };
}

const result = { cli: CLI, when: new Date().toISOString(), eps: {} };
for (const ep of EPS) {
  process.stderr.write(`ep=${ep} cold...\n`);
  const cold = await coldRuns(ep);
  process.stderr.write(`ep=${ep} warm...\n`);
  const warm = await warmRuns(ep);
  result.eps[ep] = { cold, warm };
}
writeFileSync(`${OUT}/latency.json`, JSON.stringify(result, null, 2));
console.log(JSON.stringify(result, null, 2));
