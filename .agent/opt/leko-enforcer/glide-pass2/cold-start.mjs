// Cold start on the Metal path: start the binary, send one short request, time until the answer.
// Covers process start, model map, shader archive load (or compile) and the first forward.
// Usage: node cold-start.mjs <bin> [runs=5] [extra args such as --model-dir DIR]; prints each run and the median as one JSON line.
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
const [BIN, RUNS = '5', ...EXTRA] = process.argv.slice(2);
const REQ = { mode: 'choice', state: 'block youtube for one hour', instructions: "Which broad outcome best matches the user's request?",
  options: [['change_state', 'Change rules'], ['inspect_state', 'Inspect rules'], ['conversation_or_help', 'Talk or explain']] };
const once = () => new Promise((resolve, reject) => {
  const t0 = process.hrtime.bigint();
  const p = spawn(BIN, ['--ep', 'metal', '--no-sha', ...EXTRA], { stdio: ['pipe', 'pipe', 'pipe'] });
  let err = ''; p.stderr.on('data', (d) => { err += d; });
  createInterface({ input: p.stdout }).once('line', () => { resolve({ ms: Number(process.hrtime.bigint() - t0) / 1e6, stderr: err.trim() }); p.stdin.end(); });
  p.on('exit', (c) => reject(new Error(`exit ${c}: ${err}`)));
  p.stdin.write(JSON.stringify(REQ) + '\n');
});
const runs = [];
for (let i = 0; i < Number(RUNS); i++) runs.push(await once());
const ms = runs.map((r) => +r.ms.toFixed(1));
const sorted = [...ms].sort((a, b) => a - b);
console.log(JSON.stringify({ bin: BIN.split('/').pop(), runs_ms: ms, median_ms: sorted[Math.ceil(sorted.length / 2) - 1], stderr: [...new Set(runs.map((r) => r.stderr).filter(Boolean))] }));
