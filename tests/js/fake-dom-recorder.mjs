// Fake browser for the snail loader tests: a tiny DOM that records every node and attribute,
// a virtual clock for setTimeout, and a manual requestAnimationFrame queue.
import vm from 'node:vm';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
export const EXT = resolve(ROOT, 'src/blocker-extension');
export const readExt = (p) => readFileSync(resolve(EXT, p), 'utf8');

class FakeEl {
  constructor(env, tag, ns) {
    this.env = env; this.tag = tag; this.ns = ns || null;
    this.attrs = {}; this.children = []; this.parentNode = null;
    this.style = { cssText: '' }; this.className = ''; this.textContent = ''; this.id = '';
    this.classes = new Set();
    this.classList = {
      add: (c) => { this.classes.add(c); env.classAdds.push(c); },
      remove: (c) => { this.classes.delete(c); },
      contains: (c) => this.classes.has(c),
    };
    env.created.push(this);
  }
  setAttribute(k, v) { this.attrs[k] = String(v); if (k === 'class') this.className = String(v); }
  getAttribute(k) { return k in this.attrs ? this.attrs[k] : null; }
  appendChild(c) { if (c.parentNode) c.parentNode.removeChild(c); c.parentNode = this; this.children.push(c); return c; }
  removeChild(c) { const i = this.children.indexOf(c); if (i >= 0) this.children.splice(i, 1); c.parentNode = null; return c; }
  get firstChild() { return this.children[0] || null; }
  attachShadow() { this.shadow = new FakeEl(this.env, '#shadow'); return this.shadow; }
  hasClass(c) { return this.classes.has(c) || this.className.split(' ').includes(c); }
  walk(fn) { fn(this); this.children.forEach((c) => c.walk(fn)); }
  querySelector(sel) {
    const cls = sel.replace(/^\./, ''); let hit = null;
    this.walk((n) => { if (!hit && n !== this && n.hasClass(cls)) hit = n; });
    return hit;
  }
}

export function makeEnv({ reduced = false, fontThrows = false } = {}) {
  const env = { created: [], classAdds: [], fonts: [], rafCalls: 0, raf: new Map(), timers: [], now: 0, nextId: 1 };
  const docEl = new FakeEl(env, 'html');
  const document = {
    documentElement: docEl,
    body: null,
    createElement: (t) => new FakeEl(env, t),
    createElementNS: (ns, t) => new FakeEl(env, t, ns),
    getElementById(id) { let hit = null; docEl.walk((n) => { if (n.id === id) hit = n; }); return hit; },
    fonts: { add: (f) => env.fonts.push(f) },
  };
  class FontFace {
    constructor(name, src) { if (fontThrows) throw new Error('no font'); this.name = name; this.src = src; }
    load() { return Promise.resolve(this); }
  }
  const noop = { addListener() {} };
  const sandbox = {
    document, FontFace, console, Math, String, URL, Promise,
    chrome: { runtime: { getURL: (p) => 'chrome-extension://abc/' + p, onMessage: noop } },
    MutationObserver: class { observe() {} disconnect() {} },
    location: { href: 'https://example.test/a' },
    setTimeout(fn, ms) { const id = env.nextId++; env.timers.push({ id, at: env.now + (ms || 0), fn }); return id; },
    clearTimeout(id) { env.timers = env.timers.filter((t) => t.id !== id); },
    requestAnimationFrame(fn) { const id = env.nextId++; env.rafCalls++; env.raf.set(id, fn); return id; },
    cancelAnimationFrame(id) { env.raf.delete(id); },
  };
  sandbox.window = sandbox;
  sandbox.addEventListener = () => {};
  sandbox.matchMedia = (q) => ({ matches: reduced && q.includes('prefers-reduced-motion') });
  env.ctx = vm.createContext(sandbox);
  env.document = document;
  env.load = (file) => vm.runInContext(readExt(file), env.ctx, { filename: file });
  env.rafPending = () => env.raf.size;
  env.frame = (ms) => { const cbs = [...env.raf.entries()]; env.raf.clear(); cbs.forEach(([, fn]) => fn(ms)); };
  env.advance = (ms) => {
    const end = env.now + ms;
    for (;;) {
      const due = env.timers.filter((t) => t.at <= end).sort((a, b) => a.at - b.at || a.id - b.id)[0];
      if (!due) break;
      env.timers = env.timers.filter((t) => t !== due);
      env.now = due.at;
      due.fn();
    }
    env.now = end;
  };
  env.all = (tag) => env.created.filter((n) => n.tag === tag);
  env.live = (tag) => { const out = []; docEl.walk((n) => { if (n.tag === tag) out.push(n); });
    if (env.hostEl()) env.hostEl().shadow.walk((n) => { if (n.tag === tag) out.push(n); }); return out; };
  env.hostEl = () => document.getElementById('__wae_curtain_host__');
  env.vmGet = (expr) => vm.runInContext(expr, env.ctx);
  return env;
}
