// Stage shares from a macOS `sample` file: inclusive main-thread samples per stage under a root frame.
// Usage: node stage-share.mjs <sample.txt> <rootRegex> <label=regex>...
// Wall-clock share = main-thread samples (the request runs on the main thread; rayon/GPU waits show there).
import { readFileSync } from 'node:fs';

const [file, rootPat, ...stageArgs] = process.argv.slice(2);
const stages = stageArgs.map((a) => { const i = a.indexOf('='); return [a.slice(0, i), new RegExp(a.slice(i + 1))]; });
const graph = readFileSync(file, 'utf8').split('Call graph:')[1].split(/\n\s*Total number in stack/)[0];

const nodes = [];
for (const line of graph.split('\n')) {
  const m = /^([\s+!:|]*)(\d+)\s+(.+)$/.exec(line);
  if (m) nodes.push({ depth: m[1].length, count: Number(m[2]), sym: m[3] });
}
const threadIdx = nodes.map((n, i) => (/^Thread_\d+/.test(n.sym) ? i : -1)).filter((i) => i >= 0);
const mainStart = threadIdx.find((i) => /main-thread/.test(nodes[i].sym));
const mainEnd = threadIdx.find((i) => i > mainStart) ?? nodes.length;
const main = nodes.slice(mainStart, mainEnd);

// Collect root subtrees (topmost matches only).
const rootRe = new RegExp(rootPat);
const inRoot = [];
let rootDepth = -1;
let rootTotal = 0;
for (const n of main) {
  if (rootDepth >= 0 && n.depth <= rootDepth) rootDepth = -1;
  if (rootDepth < 0 && rootRe.test(n.sym)) { rootDepth = n.depth; rootTotal += n.count; continue; }
  if (rootDepth >= 0) inRoot.push(n);
}

// For each stage, sum topmost matching frames inside the root subtrees; a frame is charged to the first stage that matches.
const totals = Object.fromEntries(stages.map(([l]) => [l, 0]));
const open = []; // stack of {depth}
for (const n of inRoot) {
  while (open.length && n.depth <= open[open.length - 1]) open.pop();
  if (open.length) continue;
  const hit = stages.find(([, re]) => re.test(n.sym));
  if (hit) { totals[hit[0]] += n.count; open.push(n.depth); }
}
const charged = Object.values(totals).reduce((a, b) => a + b, 0);
console.log(`main-thread samples ${main[0].count}; root /${rootPat}/ ${rootTotal} (${(100 * rootTotal / main[0].count).toFixed(1)}%)`);
for (const [label, n] of Object.entries(totals).sort((a, b) => b[1] - a[1])) {
  console.log(`${(100 * n / rootTotal).toFixed(1).padStart(5)}%  ${String(n).padStart(6)}  ${label}`);
}
console.log(`${(100 * (rootTotal - charged) / rootTotal).toFixed(1).padStart(5)}%  ${String(rootTotal - charged).padStart(6)}  (other / self time in root)`);
