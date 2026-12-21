// Interleaved A/B on the Metal path: production binary (c85f10d) vs the opt/glide-align build.
// Both processes stay up; requests alternate so heat and background load hit both alike.
// Usage: node ab-metal.mjs <oldBin> <newBin> <rounds>
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
const [OLD, NEW, ROUNDS = '8'] = process.argv.slice(2);
const OPTIONS = [['change_state', 'Change rules'], ['inspect_state', 'Inspect rules'], ['conversation_or_help', 'Talk or explain']];
const INSTR = "Which broad outcome best matches the user's request?";
const SHORT = 'block youtube for one hour';
const LONG = 'I have a big exam on Thursday and I keep losing whole evenings to videos and feeds. Please block youtube, reddit, twitter and instagram on this laptop from six in the evening until midnight every weekday this week, but keep the university portal, the library site, google docs and my email open because I need them to study and to send drafts to my group. If I try to open one of the blocked sites, show me a short reminder about the exam instead of the page, and do not let me turn the block off from the menu bar unless I wait ten minutes. On Saturday and Sunday the block can stop at nine in the evening so I can relax a bit, and please also mute notifications from the chat apps during the same hours if that is possible.';
const choice = (state) => ({ mode: 'choice', state, instructions: INSTR, options: OPTIONS });
const items = Array.from({ length: 8 }, (_, i) => ({ state: i % 2 ? LONG : `${SHORT} ${i}`, instructions: INSTR, options: OPTIONS }));
const now = () => Number(process.hrtime.bigint()) / 1e6;
function start(bin) {
  const p = spawn(bin, ['--ep', 'metal', '--no-sha'], { stdio: ['pipe', 'pipe', 'ignore'] });
  const w = []; createInterface({ input: p.stdout }).on('line', (l) => w.shift()?.(l));
  const ask = (o) => new Promise((r) => { const t0 = now(); w.push(() => r(now() - t0)); p.stdin.write(JSON.stringify(o) + '\n'); });
  return { ask, stop: () => p.stdin.end() };
}
const med = (xs) => { const s = [...xs].sort((a, b) => a - b); return +s[Math.ceil(s.length / 2) - 1].toFixed(2); };
const c = { old: start(OLD), new: start(NEW) };
const t = { old: { short: [], long: [], b8: [] }, new: { short: [], long: [], b8: [] } };
for (const k of ['old', 'new']) for (let i = 0; i < 5; i++) { await c[k].ask(choice(SHORT)); await c[k].ask(choice(LONG)); }
for (let r = 0; r < Number(ROUNDS); r++) {
  const order = r % 2 ? ['new', 'old'] : ['old', 'new'];
  for (let i = 0; i < 10; i++) for (const k of order) t[k].short.push(await c[k].ask(choice(SHORT)));
  for (let i = 0; i < 5; i++) for (const k of order) t[k].long.push(await c[k].ask(choice(LONG)));
  for (const k of order) t[k].b8.push(await c[k].ask({ mode: 'batch_choice', items }));
}
for (const k of ['old', 'new']) c[k].stop();
const out = {};
for (const k of ['old', 'new']) out[k] = { short_ms: med(t[k].short), long_ms: med(t[k].long), batch8_ms: med(t[k].b8), n_short: t[k].short.length };
console.log(JSON.stringify(out));
