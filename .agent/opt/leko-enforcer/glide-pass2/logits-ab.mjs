// Same requests to two glide binaries on the Metal path; prints the max-abs difference of every
// returned probability and margin, ignoring latency_ms (0 means bit-identical output). Usage: node logits-ab.mjs <oldBin> <newBin>
// Optional OLD_ARGS / NEW_ARGS: JSON arrays of extra CLI args, such as ["--model-dir", "DIR"].
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
const [OLD, NEW] = process.argv.slice(2);
const OPTIONS = [['change_state', 'Change rules'], ['inspect_state', 'Inspect rules'], ['conversation_or_help', 'Talk or explain']];
const INSTR = "Which broad outcome best matches the user's request?";
const SHORT = 'block youtube for one hour';
const LONG = 'I have a big exam on Thursday and I keep losing whole evenings to videos and feeds. Please block youtube, reddit, twitter and instagram on this laptop from six in the evening until midnight every weekday this week, but keep the university portal, the library site, google docs and my email open because I need them to study and to send drafts to my group. If I try to open one of the blocked sites, show me a short reminder about the exam instead of the page, and do not let me turn the block off from the menu bar unless I wait ten minutes. On Saturday and Sunday the block can stop at nine in the evening so I can relax a bit, and please also mute notifications from the chat apps during the same hours if that is possible.';
const choice = (state) => ({ mode: 'choice', state, instructions: INSTR, options: OPTIONS });
const items = Array.from({ length: 8 }, (_, i) => ({ state: i % 2 ? LONG : `${SHORT} ${i}`, instructions: INSTR, options: OPTIONS }));
const reqs = { short: choice(SHORT), long: choice(LONG), batch8: { mode: 'batch_choice', items } };
function start(bin, extra = []) {
  const p = spawn(bin, ['--ep', 'metal', '--no-sha', ...extra], { stdio: ['pipe', 'pipe', 'ignore'] });
  const w = []; createInterface({ input: p.stdout }).on('line', (l) => w.shift()?.(l));
  const ask = (o) => new Promise((r) => { w.push((l) => r(JSON.parse(l))); p.stdin.write(JSON.stringify(o) + '\n'); });
  return { ask, stop: () => p.stdin.end() };
}
const probs = (v, acc = []) => { if (typeof v === 'number') acc.push(v); else if (Array.isArray(v)) v.forEach((x) => probs(x, acc)); else if (v && typeof v === 'object') for (const x of Object.values(v)) probs(x, acc); return acc; };
const top = (v) => JSON.stringify(v, (k, x) => (typeof x === 'number' ? undefined : x));
const args = (v) => (process.env[v] ? JSON.parse(process.env[v]) : []);
const a = start(OLD, args('OLD_ARGS')), b = start(NEW, args('NEW_ARGS'));
const out = {};
for (const [name, req] of Object.entries(reqs)) {
  const [x, y] = [await a.ask(req), await b.ask(req)];
  const strip = (o) => JSON.parse(JSON.stringify(o, (k, v) => (k === 'latency_ms' ? undefined : v)));
  const [sx, sy] = [strip(x), strip(y)];
  const [px, py] = [probs(sx), probs(sy)];
  const diff = px.length === py.length ? Math.max(...px.map((v, i) => Math.abs(v - py[i]))) : NaN;
  out[name] = { max_abs: diff, n_values: px.length, same_labels: top(sx) === top(sy), bit_identical: JSON.stringify(sx) === JSON.stringify(sy) };
}
a.stop(); b.stop();
console.log(JSON.stringify(out));
