import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { EXT, makeEnv, readExt } from './support/fake-dom-recorder.mjs';

function boot(opts) {
  const env = makeEnv(opts);
  env.load('ui/snail-loader.js');
  env.load('inspection_curtain.js');
  env.snail = env.ctx.__LEKO_SNAIL__;
  env.curtain = env.ctx.__WAE_CURTAIN__;
  return env;
}

function textFiles(dir, out = []) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) textFiles(p, out);
    else if (/\.(js|mjs|json|html|css|txt)$/.test(name)) out.push(p);
  }
  return out;
}

const EXPECT_PATHS = [
  'M -114 14.2 Q -52 13.6 0 14.2 T 100 14.2',
  'M 0 14.0 Q -1.5 11.4 -3.0 10.6 M 0 14.0 Q 1.0 11.2 2.4 10.4',
  'M -2.0 13.9 L 2.0 13.9',
  'M 0 14.0 Q -1.2 11.6 -2.2 10.9 M 0.5 14.0 L 1.8 11.6',
  'M -25 13.2 L 17 13.2 C 20.6 13.2 22.2 10.6 21.4 7.8 C 20.6 5.0 17.6 4.2 15.2 4.8 C 13.2 5.3 12.2 7.2 10.2 7.6 L -13.5 8.4 C -18.5 8.8 -22.5 11.2 -25 13.2 Z',
  'M 18.8 5.0 Q 21.4 -1.2 23.6 -3.8',
  'M 16.5 4.8 Q 17.8 -1.0 19.2 -3.3',
  'M -13.5 7.5 C -17.5 1.5 -14.5 -11.5 -2.5 -13.5 C 8.5 -15.2 14.2 -5.5 11.2 4.5 C 9.2 10.2 -6.5 10.8 -13.5 7.5 Z',
  'M 7.5 4.8 C 10.2 0.2 7.2 -8.2 -1.2 -8.8 C -8.8 -9.2 -11.5 -2.2 -8.5 3.2 C -6.0 7.2 1.2 6.8 3.2 2.2 C 4.6 -1.2 1.8 -4.2 -1.4 -3.8 C -3.8 -3.5 -4.4 -0.8 -2.8 0.6',
  'M -4.2 1.5 C -6.0 1.5 -6.8 -0.6 -5.2 -2.0 C -4.4 -3.7 -1.5 -4.0 -0.2 -2.5 C 1.6 -3.2 3.6 -1.5 3.1 0.5 C 3.6 2.1 1.8 3.2 -0.3 2.7 C -1.6 3.3 -3.5 2.8 -4.2 1.5 Z',
];

test('the cover shows the snail and status text instead of the security message', () => {
  const env = boot();
  const paths = env.all('path').map((p) => p.attrs.d);
  for (const d of EXPECT_PATHS) assert.ok(paths.includes(d), 'missing path ' + d);
  assert.equal(paths.filter((d) => d === EXPECT_PATHS[9]).length, 5);
  assert.equal(env.all('circle').length, 3);
  const svg = env.all('svg')[0];
  assert.equal(svg.attrs.viewBox, '-114 -36 214 62');
  assert.equal(svg.attrs['stroke-linecap'], 'round');
  // Every SVG node is made through createElementNS in the SVG namespace.
  for (const n of env.created.filter((c) => ['svg', 'g', 'path', 'circle', 'defs', 'mask', 'rect'].includes(c.tag))) {
    assert.equal(n.ns, 'http://www.w3.org/2000/svg', n.tag);
  }
  const text = env.all('p')[0];
  assert.equal(text.textContent, 'Checking page contents...');
  assert.equal(env.fonts.length, 1);
  assert.equal(env.fonts[0].name, 'Patrick Hand Local');
  assert.ok(env.fonts[0].src.includes('chrome-extension://abc/ui/patrick-hand-regular.woff2'));
  // The old messages appear nowhere in the extension, and no HTML string parsing is used.
  for (const f of textFiles(EXT)) {
    const body = readFileSync(f, 'utf8');
    assert.ok(!body.includes('Verifying page security'), f);
    assert.ok(!body.includes('Verifying updated route'), f);
  }
  const forbidden = /innerHTML|outerHTML|insertAdjacentHTML|DOMParser|\beval\s*\(|new Function|\bonclick\s*=|javascript:/;
  for (const f of ['ui/snail-loader.js', 'inspection_curtain.js']) assert.ok(!forbidden.test(readExt(f)), f);
  const manifest = JSON.parse(readExt('manifest.json'));
  const first = manifest.content_scripts[0].js;
  assert.ok(first.indexOf('ui/snail-loader.js') >= 0 && first.indexOf('ui/snail-loader.js') < first.indexOf('inspection_curtain.js'));
  assert.ok(!('content_security_policy' in manifest));
});

// Puff formulas at lifeU = 0.6 (elapsed 0.75 of 1.25 s, traveled 20).
function assertPuffFormulas(S) {
  const p = { active: true, birthScroll: 100, birthElapsed: 0, driftY: -4.0, rot: -10 };
  const sim3 = { elapsed: 0.75, scroll: 120 };
  const u = 0.6, dis = (u - 0.45) / 0.55;
  const f = S.puffFrame(sim3, p);
  const want = `translate(${(-26.5 - 20 * 0.72 - u * 5).toFixed(2)} ${(10.6 - 4.0 * Math.pow(u, 0.85)).toFixed(2)}) rotate(${(-10 * u).toFixed(1)}) scale(${(0.36 + 1.42 * Math.pow(u, 0.72)).toFixed(3)})`;
  assert.equal(f.transform, want);
  assert.ok(Math.abs(f.opacity - 0.86 * (1 - Math.pow(dis, 1.35))) < 1e-12);
  assert.equal(S.puffFrame({ elapsed: 1.3, scroll: 130 }, p).opacity, 0); // past its life: hidden
  assert.ok(S.puffFrame({ elapsed: 0.01, scroll: 100 }, p).opacity < 0.2); // fading in
}

test('the snail moves at a constant pace and the smoke trail follows the spec', () => {
  const env = boot();
  const S = env.snail;
  // Constant pace: equal frame gaps move the scroll by equal amounts.
  const sim = S.createSim();
  S.advance(sim, 1000);
  const steps = [];
  for (let i = 1; i <= 20; i++) { const before = sim.scroll; S.advance(sim, 1000 + i * 16); steps.push(sim.scroll - before); }
  steps.forEach((s) => assert.ok(Math.abs(s - 0.016 * 52) < 1e-9));
  // A hidden tab: a 30 s gap counts as one capped step.
  const before = sim.scroll;
  const dt = S.advance(sim, 40000);
  assert.equal(dt, 0.05);
  assert.ok(Math.abs(sim.scroll - before - 0.05 * 52) < 1e-9);
  // Wrap, marks and glide at sample values.
  assert.equal(S.wrap(0, 210), -105);
  assert.equal(S.wrap(105, 210), 0);
  assert.equal(S.wrap(-30 - 10, 210), 65);
  assert.equal(S.markTransform(10, 40), 'translate(-75.00 0)');
  const g = S.glideTransforms(0.5), sn = Math.sin(0.5 * 8.5);
  assert.equal(g.root, `translate(${(0.4 * sn).toFixed(2)} 0)`);
  assert.equal(g.body, `translate(0 13.2) scale(${(1.035 + 0.01 * sn).toFixed(4)} ${(1.0 - 0.018 * sn).toFixed(4)}) translate(0 -13.2)`);
  assert.equal(g.shell, `translate(0 ${(-Math.abs(sn) * 0.42).toFixed(2)})`);
  assert.equal(g.antennae, `rotate(${(6.5 + 1.2 * sn).toFixed(2)} 18 5)`);
  // Spawns every 19 scroll units from slot cursor % 5 with the spec drift and rotation.
  const s2 = S.createSim();
  let t = 0;
  S.advance(s2, t);
  while (s2.scroll < 19 * 6) { t += 16; S.advance(s2, t); }
  assert.equal(s2.cursor, 7);
  assert.equal(s2.puffs.length, 5);
  // Cursor 5 reuses slot 0 (odd: drift -5.4, rot 10); cursor 6 reuses slot 1 (even: drift -4.0, rot -10).
  assert.ok(Math.abs(s2.puffs[0].birthScroll - 19 * 5) < 52 * 0.016);
  assert.ok(Math.abs(s2.puffs[1].birthScroll - 19 * 6) < 52 * 0.016);
  assert.equal(s2.puffs[0].driftY, -5.4);
  assert.equal(s2.puffs[0].rot, 10);
  assert.equal(s2.puffs[1].driftY, -4.0);
  assert.equal(s2.puffs[1].rot, -10);
  assertPuffFormulas(S);
  // Live loop: never more than 5 puff nodes, even after thousands of frames.
  for (let i = 1; i <= 3000; i++) env.frame(i * 16);
  assert.equal(env.all('path').filter((n) => n.attrs.d === EXPECT_PATHS[9]).length, 5);
  assert.equal(env.rafPending(), 1);
});

test('status lines change every 1.1 s after a 110 ms delay and fast checks never flash', () => {
  const env = boot();
  const wrapEl = env.all('div').find((d) => d.className === 'leko-snail');
  const text = env.all('p')[0];
  const on = () => wrapEl.classes.has('leko-snail-on');
  assert.ok(!on());
  env.advance(109);
  assert.ok(!on(), 'snail must wait 110 ms');
  env.advance(1);
  assert.ok(on());
  env.advance(800); // t = 910 ms: fade out begins
  assert.equal(text.textContent, 'Checking page contents...');
  assert.ok(text.classes.has('leko-snail-fading'));
  env.advance(189);
  assert.equal(text.textContent, 'Checking page contents...');
  env.advance(1); // t = 1100 ms
  assert.equal(text.textContent, 'Reading page details...');
  assert.ok(!text.classes.has('leko-snail-fading'));
  env.advance(1099);
  assert.equal(text.textContent, 'Reading page details...');
  env.advance(1);
  assert.equal(text.textContent, 'Checking your rules...');
  env.advance(1100);
  assert.equal(text.textContent, 'Almost ready...');
  env.advance(60000);
  assert.equal(text.textContent, 'Almost ready...'); // stays, no loop
  assert.equal(env.timers.length, 0);
  assert.equal(env.all('circle').length, 3); // no progress dots
  // A fast check: lifted before 110 ms, the snail is never painted.
  const fast = boot();
  fast.advance(50);
  fast.curtain.lift();
  fast.advance(500);
  assert.ok(!fast.classAdds.includes('leko-snail-on'));
});

test('the loader follows the theme tokens, reduced motion and any screen size', () => {
  const env = boot();
  const css = env.all('style').map((s) => s.textContent).join('\n');
  for (const hex of ['#111111', '#F2F2F2', '#A3A3A3', '#666666', '#F5F5F3', '#171717', '#595959', '#8C8C8C']) assert.ok(css.includes(hex), hex);
  assert.match(css, /@media \(prefers-color-scheme: light\)\{:host\{--page-bg:#F5F5F3/);
  assert.match(css, /@media \(prefers-reduced-motion: reduce\)/);
  assert.match(css, /min\(280px, ?calc\(100vw - 48px\)\)/);
  assert.match(css, /clamp\(18px,2\.1vw,21px\)/);
  assert.match(css, /"Patrick Hand Local","Patrick Hand","Bradley Hand",cursive/);
  assert.match(css, /var\(--page-bg\)/);
  assert.ok(!/#121212|#e0e0e0/i.test(css));
  assert.ok(env.rafPending() === 1);
  // Reduced motion: one still frame, zero animation frames, two fading puffs, text still works.
  const calm = boot({ reduced: true });
  assert.equal(calm.rafCalls, 0);
  const visible = calm.all('path').filter((n) => n.attrs.d === EXPECT_PATHS[9] && Number(n.attrs.opacity) > 0);
  assert.equal(visible.length, 2);
  assert.ok(calm.all('g').some((g) => g.attrs.id === 'snail-root' && g.attrs.transform));
  calm.advance(5000);
  assert.equal(calm.rafCalls, 0);
  assert.equal(calm.all('p')[0].textContent, 'Almost ready...');
  // A font that cannot load still gives a working cover (fallback stack in the CSS).
  const noFont = boot({ fontThrows: true });
  assert.equal(noFont.fonts.length, 0);
  assert.equal(noFont.all('p')[0].textContent, 'Checking page contents...');
  assert.equal(noFont.rafPending(), 1);
});

test('the loader stops when the page is lifted or blocked and never mounts twice', () => {
  const env = boot();
  const count = () => env.live('svg').length;
  assert.equal(count(), 1);
  assert.equal(env.rafPending(), 1);
  // Route-change remounts reuse the one loader and the one loop.
  env.curtain.mount();
  env.curtain.mount();
  assert.equal(count(), 1);
  assert.equal(env.all('svg').length, 1);
  assert.equal(env.rafPending(), 1);
  env.frame(16);
  assert.equal(env.rafPending(), 1);
  // Lift: the loop stops at once and the nodes go away.
  env.curtain.lift();
  assert.equal(env.rafPending(), 0);
  env.advance(300);
  assert.equal(env.hostEl(), null);
  assert.equal(env.snail.isMounted(), false);
  assert.equal(env.timers.length, 0);
  // A new page check builds exactly one fresh loader.
  env.curtain.mount();
  assert.equal(count(), 1);
  assert.equal(env.rafPending(), 1);
  // Block: the loop stops, the snail is removed, the block message is shown.
  env.curtain.showBlock('blocked_site');
  assert.equal(env.rafPending(), 0);
  assert.equal(count(), 0);
  assert.equal(env.snail.isMounted(), false);
  assert.ok(env.live('div').some((d) => d.className === 'curtain-block-title'));
  // Mounting after a block brings back one snail and one loop.
  env.curtain.mount();
  assert.equal(count(), 1);
  assert.equal(env.rafPending(), 1);
  assert.ok(!env.live('div').some((d) => d.className === 'curtain-block-title'));
});
