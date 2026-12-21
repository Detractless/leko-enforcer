// Per-stage Metal GPU time via LEKO_GLIDE_GPU_STAGES=1 on a given glide-eval-cli binary.
// Usage: node gpu-stages.mjs <cli> <out.json>
import { spawn } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';

const [CLI, OUT] = process.argv.slice(2);
const OPTIONS = [['change_state', 'Change rules'], ['inspect_state', 'Inspect rules'], ['conversation_or_help', 'Talk or explain']];
const INSTR = "Which broad outcome best matches the user's request?";
const SHORT = 'block youtube for one hour';
const LONG = ['I have a big exam on Thursday and I keep losing whole evenings to videos and feeds.',
  'Please block youtube, reddit, twitter and instagram on this laptop from six in the evening',
  'until midnight every weekday this week, but keep the university portal, the library site,',
  'google docs and my email open because I need them to study and to send drafts to my group.',
  'If I try to open one of the blocked sites, show me a short reminder about the exam instead of',
  'the page, and do not let me turn the block off from the menu bar unless I wait ten minutes.',
  'On Saturday and Sunday the block can stop at nine in the evening so I can relax a bit, and',
  'please also mute notifications from the chat apps during the same hours if that is possible.'].join(' ');
const choice = (state) => ({ mode: 'choice', state, instructions: INSTR, options: OPTIONS });
const items = Array.from({ length: 8 }, (_, i) => ({ state: i % 2 ? LONG : `${SHORT} ${i}`, instructions: INSTR, options: OPTIONS }));

const p = spawn(CLI, ['--ep', 'metal', '--no-sha'], { stdio: ['pipe', 'pipe', 'pipe'], env: { ...process.env, LEKO_GLIDE_GPU_STAGES: '1' } });
const out = createInterface({ input: p.stdout });
const err = createInterface({ input: p.stderr });
const waiters = [];
let stageLines = [];
out.on('line', (l) => waiters.shift()?.(l));
err.on('line', (l) => { if (l.startsWith('glide-gpu-stages ')) stageLines.push(JSON.parse(l.slice(17))); });
const ask = (obj) => new Promise((res) => { waiters.push(res); p.stdin.write(`${JSON.stringify(obj)}\n`); });

const med = (xs) => { const s = [...xs].sort((a, b) => a - b); return +s[Math.ceil(s.length / 2) - 1].toFixed(2); };
async function collect(label, req, warm, n) {
  for (let i = 0; i < warm; i++) await ask(req);
  await new Promise((r) => setTimeout(r, 50));
  stageLines = [];
  for (let i = 0; i < n; i++) await ask(req);
  await new Promise((r) => setTimeout(r, 100));
  // A length-bucketed batch (plan step 5) prints one stage line per group: sum each request's lines.
  const per = stageLines.length / n;
  if (!Number.isInteger(per) || per < 1) throw new Error(`${label}: ${stageLines.length} stage lines for ${n} requests`);
  const runs = Array.from({ length: n }, (_, i) => stageLines.slice(i * per, (i + 1) * per)).map((g) => ({
    batch: per === 1 ? g[0].batch : g.map((r) => r.batch).join("+"), seq_len: per === 1 ? g[0].seq_len : g.map((r) => r.seq_len).join("+"),
    command_buffers: g.reduce((a, r) => a + r.command_buffers, 0), gpu_total_ms: g.reduce((a, r) => a + r.gpu_total_ms, 0),
    stages_ms: Object.fromEntries(Object.keys(g[0].stages_ms).map((k) => [k, g.reduce((a, r) => a + r.stages_ms[k], 0)])),
  }));
  const names = Object.keys(runs[0].stages_ms);
  const stages = Object.fromEntries(names.map((k) => [k, med(runs.map((r) => r.stages_ms[k]))]));
  const total = med(runs.map((r) => r.gpu_total_ms));
  const share = Object.fromEntries(names.map((k) => [k, +(100 * stages[k] / total).toFixed(1)]));
  return { label, n: runs.length, batch: runs[0].batch, seq_len: runs[0].seq_len, command_buffers: runs[0].command_buffers,
    gpu_total_ms_median: total, stages_ms_median: stages, stage_share_pct: share };
}

const result = [];
result.push(await collect('short', choice(SHORT), 3, 15));
result.push(await collect('long', choice(LONG), 2, 10));
result.push(await collect('batch8', { mode: 'batch_choice', items }, 1, 5));
p.stdin.end();
await new Promise((r) => p.once('exit', r));
writeFileSync(OUT, JSON.stringify(result, null, 2));
console.log(JSON.stringify(result, null, 2));
