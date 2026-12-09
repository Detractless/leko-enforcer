// snail-loader.js - hand-drawn snail cover shown while a page is being checked.
// Every node is built with createElementNS / createElement + setAttribute + textContent.
// No HTML strings, no eval, no inline handlers (the extension runs under the MV3 default CSP).
(function () {
  'use strict';

  var SVG_NS = 'http://www.w3.org/2000/svg';
  var SPEED = 52, SPAN = 210; // scroll units per second (constant: no easing, no pauses) and wrap span
  var DT_MIN = 0.001, DT_MAX = 0.05; // dt cap: a hidden tab must not make the snail jump
  var POOL = 5, SPAWN_EVERY = 19.0, PUFF_LIFE = 1.25;
  var DELAY_MS = 110, STEP_MS = 1100, FADE_MS = 190;
  var LINES = ['Checking page contents...', 'Reading page details...', 'Checking your rules...', 'Almost ready...'];
  var FONT_NAME = 'Patrick Hand Local';
  var STATIC_ELAPSED = 0.8;

  var P = {
    ground: 'M -114 14.2 Q -52 13.6 0 14.2 T 100 14.2',
    marks: [
      { d: 'M 0 14.0 Q -1.5 11.4 -3.0 10.6 M 0 14.0 Q 1.0 11.2 2.4 10.4', offset: 40 },
      { d: 'M -2.0 13.9 L 2.0 13.9', offset: -30, width: '1.8' },
      { d: 'M 0 14.0 Q -1.2 11.6 -2.2 10.9 M 0.5 14.0 L 1.8 11.6', offset: 105 }
    ],
    body: 'M -25 13.2 L 17 13.2 C 20.6 13.2 22.2 10.6 21.4 7.8 C 20.6 5.0 17.6 4.2 15.2 4.8 C 13.2 5.3 12.2 7.2 10.2 7.6 L -13.5 8.4 C -18.5 8.8 -22.5 11.2 -25 13.2 Z',
    antenna1: 'M 18.8 5.0 Q 21.4 -1.2 23.6 -3.8',
    antenna2: 'M 16.5 4.8 Q 17.8 -1.0 19.2 -3.3',
    shell: 'M -13.5 7.5 C -17.5 1.5 -14.5 -11.5 -2.5 -13.5 C 8.5 -15.2 14.2 -5.5 11.2 4.5 C 9.2 10.2 -6.5 10.8 -13.5 7.5 Z',
    spiral: 'M 7.5 4.8 C 10.2 0.2 7.2 -8.2 -1.2 -8.8 C -8.8 -9.2 -11.5 -2.2 -8.5 3.2 C -6.0 7.2 1.2 6.8 3.2 2.2 C 4.6 -1.2 1.8 -4.2 -1.4 -3.8 C -3.8 -3.5 -4.4 -0.8 -2.8 0.6',
    puff: 'M -4.2 1.5 C -6.0 1.5 -6.8 -0.6 -5.2 -2.0 C -4.4 -3.7 -1.5 -4.0 -0.2 -2.5 C 1.6 -3.2 3.6 -1.5 3.1 0.5 C 3.6 2.1 1.8 3.2 -0.3 2.7 C -1.6 3.3 -3.5 2.8 -4.2 1.5 Z'
  };

  var THEME_CSS = [
    ':host{--page-bg:#111111;--ink-primary:#F2F2F2;--ink-secondary:#A3A3A3;--ink-muted:#666666;}',
    '@media (prefers-color-scheme: light){:host{--page-bg:#F5F5F3;--ink-primary:#171717;--ink-secondary:#595959;--ink-muted:#8C8C8C;}}',
    '.leko-snail{display:flex;flex-direction:column;align-items:center;justify-content:center;gap:16px;width:100%;height:100%;padding:24px;box-sizing:border-box;background:var(--page-bg);opacity:0;transition:opacity 190ms ease;}',
    '.leko-snail.leko-snail-on{opacity:1;}',
    '.leko-snail-svg{width:min(280px,calc(100vw - 48px));height:auto;overflow:visible;}',
    '.leko-snail-text-box{min-height:30px;display:flex;align-items:center;justify-content:center;}',
    '.leko-snail-text{font:400 clamp(18px,2.1vw,21px)/1.3 "Patrick Hand Local","Patrick Hand","Bradley Hand",cursive;letter-spacing:0.01em;color:var(--ink-secondary);text-align:center;margin:0;transition:opacity 190ms ease;}',
    '.leko-snail-text.leko-snail-fading{opacity:0;}',
    '@media (prefers-reduced-motion: reduce){.leko-snail,.leko-snail-text{transition:none;}}'
  ].join('\n');

  // ---- pure math (also exported for tests) ----
  function wrap(pos, span) {
    return (((pos % span) + span) % span) - span / 2;
  }

  function glideTransforms(elapsed) {
    var g = Math.sin(elapsed * 8.5);
    return {
      root: 'translate(' + (0.4 * g).toFixed(2) + ' 0)',
      body: 'translate(0 13.2) scale(' + (1.035 + 0.01 * g).toFixed(4) + ' ' + (1.0 - 0.018 * g).toFixed(4) + ') translate(0 -13.2)',
      shell: 'translate(0 ' + (-Math.abs(g) * 0.42).toFixed(2) + ')',
      antennae: 'rotate(' + (6.5 + 1.2 * g).toFixed(2) + ' 18 5)'
    };
  }

  function markTransform(scroll, offset) {
    return 'translate(' + wrap(-scroll + offset, SPAN).toFixed(2) + ' 0)';
  }

  function createSim() {
    var puffs = [];
    for (var i = 0; i < POOL; i++) puffs.push({ active: false, birthScroll: 0, birthElapsed: 0, driftY: 0, rot: 0 });
    return { elapsed: 0, scroll: 0, cursor: 0, nextSpawn: 0, last: null, puffs: puffs };
  }

  function spawn(sim) {
    var c = sim.cursor;
    var p = sim.puffs[c % POOL];
    p.active = true;
    p.birthScroll = sim.scroll;
    p.birthElapsed = sim.elapsed;
    p.driftY = -4.0 - (c % 2) * 1.4;
    p.rot = (c % 2 === 0 ? -1 : 1) * 10;
    sim.cursor = c + 1;
  }

  function advance(sim, nowMs) {
    var dt = DT_MIN;
    if (sim.last !== null) dt = Math.min(DT_MAX, Math.max(DT_MIN, (nowMs - sim.last) / 1000));
    sim.last = nowMs;
    sim.elapsed += dt;
    sim.scroll += dt * SPEED;
    while (sim.scroll >= sim.nextSpawn) {
      spawn(sim);
      sim.nextSpawn += SPAWN_EVERY;
    }
    return dt;
  }

  // Returns { transform, opacity } for one pooled puff; opacity 0 when it is not alive.
  function puffFrame(sim, p) {
    var lifeU = p.active ? (sim.elapsed - p.birthElapsed) / PUFF_LIFE : -1;
    if (!(lifeU >= 0 && lifeU < 1)) return { transform: '', opacity: 0 };
    var traveled = sim.scroll - p.birthScroll;
    var wx = -26.5 - traveled * 0.72 - lifeU * 5.0;
    var wy = 10.6 + p.driftY * Math.pow(lifeU, 0.85);
    var scale = 0.36 + 1.42 * Math.pow(lifeU, 0.72);
    var fadeIn = Math.min(1, lifeU / 0.10);
    var dissolveU = Math.max(0, (lifeU - 0.45) / 0.55);
    var fadeOut = 1 - Math.pow(dissolveU, 1.35);
    return {
      transform: 'translate(' + wx.toFixed(2) + ' ' + wy.toFixed(2) + ') rotate(' + (p.rot * lifeU).toFixed(1) + ') scale(' + scale.toFixed(3) + ')',
      opacity: 0.86 * fadeIn * fadeOut
    };
  }

  // One still frame for reduced motion: two fading puffs behind the tail, no loop.
  function staticSim() {
    var sim = createSim();
    sim.elapsed = STATIC_ELAPSED;
    sim.scroll = STATIC_ELAPSED * SPEED;
    sim.puffs[0] = { active: true, birthScroll: sim.scroll - 6, birthElapsed: sim.elapsed - 0.3, driftY: -4.0, rot: -10 };
    sim.puffs[1] = { active: true, birthScroll: sim.scroll - 19, birthElapsed: sim.elapsed - 0.8, driftY: -5.4, rot: 10 };
    sim.cursor = 2;
    return sim;
  }

  // ---- DOM building ----
  function svgEl(tag, attrs) {
    var el = document.createElementNS(SVG_NS, tag);
    for (var k in attrs) el.setAttribute(k, String(attrs[k]));
    return el;
  }

  function pathEl(d, attrs) {
    var a = attrs || {};
    a.d = d;
    return svgEl('path', a);
  }

  function buildMask() {
    var defs = svgEl('defs', {});
    var grad = svgEl('linearGradient', { id: 'snail-fade-grad', x1: '0', y1: '0', x2: '1', y2: '0' });
    [['0', '0'], ['0.1', '1'], ['0.9', '1'], ['1', '0']].forEach(function (s) {
      grad.appendChild(svgEl('stop', { offset: s[0], 'stop-color': '#ffffff', 'stop-opacity': s[1] }));
    });
    var box = { x: '-114', y: '-36', width: '214', height: '62' };
    var mask = svgEl('mask', { id: 'snail-world-mask', maskUnits: 'userSpaceOnUse', x: box.x, y: box.y, width: box.width, height: box.height });
    mask.appendChild(svgEl('rect', { x: box.x, y: box.y, width: box.width, height: box.height, fill: 'url(#snail-fade-grad)' }));
    defs.appendChild(grad);
    defs.appendChild(mask);
    return defs;
  }

  function buildSnail(refs) {
    var ink = 'var(--ink-primary)';
    var root = svgEl('g', { id: 'snail-root' });
    var bodyGroup = svgEl('g', { id: 'snail-body-group' });
    bodyGroup.appendChild(pathEl(P.body, { fill: 'var(--page-bg)', stroke: ink, 'stroke-width': '2.0' }));
    bodyGroup.appendChild(svgEl('circle', { cx: '18.5', cy: '7.5', r: '1.2', fill: ink }));
    var antennae = svgEl('g', { id: 'snail-antennae', stroke: ink, 'stroke-width': '1.6', fill: 'none' });
    antennae.appendChild(pathEl(P.antenna1, { fill: 'none' }));
    antennae.appendChild(svgEl('circle', { cx: '23.6', cy: '-3.8', r: '1.2', fill: ink, stroke: 'none' }));
    antennae.appendChild(pathEl(P.antenna2, { fill: 'none' }));
    antennae.appendChild(svgEl('circle', { cx: '19.2', cy: '-3.3', r: '1.1', fill: ink, stroke: 'none' }));
    bodyGroup.appendChild(antennae);
    var shellGroup = svgEl('g', { id: 'snail-shell-group' });
    shellGroup.appendChild(pathEl(P.shell, { fill: 'var(--page-bg)', stroke: ink, 'stroke-width': '2.05' }));
    shellGroup.appendChild(pathEl(P.spiral, { fill: 'none', stroke: 'var(--ink-secondary)', 'stroke-width': '1.6' }));
    root.appendChild(bodyGroup);
    root.appendChild(shellGroup);
    refs.root = root;
    refs.body = bodyGroup;
    refs.shell = shellGroup;
    refs.antennae = antennae;
    return root;
  }

  function buildWorld(refs) {
    var world = svgEl('g', { id: 'snail-world', mask: 'url(#snail-world-mask)' });
    world.appendChild(pathEl(P.ground, { fill: 'none', stroke: 'var(--ink-muted)', 'stroke-width': '1.45', opacity: '0.62' }));
    var marks = svgEl('g', { fill: 'none', stroke: 'var(--ink-muted)', 'stroke-width': '1.3', opacity: '0.65' });
    refs.marks = P.marks.map(function (m) {
      var node = pathEl(m.d, m.width ? { 'stroke-width': m.width } : {});
      marks.appendChild(node);
      return { node: node, offset: m.offset };
    });
    world.appendChild(marks);
    refs.puffs = [];
    for (var j = 0; j < POOL; j++) {
      var puff = pathEl(P.puff, { fill: 'var(--ink-primary)', opacity: '0' });
      refs.puffs.push(puff);
      world.appendChild(puff);
    }
    world.appendChild(buildSnail(refs));
    return world;
  }

  function buildUi(refs) {
    var wrapEl = document.createElement('div');
    wrapEl.className = 'leko-snail';
    var svg = svgEl('svg', { viewBox: '-114 -36 214 62', 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'aria-hidden': 'true' });
    svg.setAttribute('class', 'leko-snail-svg');
    svg.appendChild(buildMask());
    svg.appendChild(buildWorld(refs));
    var box = document.createElement('div');
    box.className = 'leko-snail-text-box';
    var text = document.createElement('p');
    text.className = 'leko-snail-text';
    text.textContent = LINES[0];
    box.appendChild(text);
    wrapEl.appendChild(svg);
    wrapEl.appendChild(box);
    refs.wrap = wrapEl;
    refs.text = text;
    return wrapEl;
  }

  function render(st) {
    var sim = st.sim, r = st.refs;
    var g = glideTransforms(sim.elapsed);
    r.root.setAttribute('transform', g.root);
    r.body.setAttribute('transform', g.body);
    r.shell.setAttribute('transform', g.shell);
    r.antennae.setAttribute('transform', g.antennae);
    r.marks.forEach(function (m) { m.node.setAttribute('transform', markTransform(sim.scroll, m.offset)); });
    for (var j = 0; j < POOL; j++) {
      var f = puffFrame(sim, sim.puffs[j]);
      if (f.opacity > 0) r.puffs[j].setAttribute('transform', f.transform);
      r.puffs[j].setAttribute('opacity', f.opacity > 0 ? f.opacity.toFixed(3) : '0');
    }
  }

  // ---- lifecycle ----
  var state = null;
  var themeRoot = null;

  function reducedMotion() {
    try {
      return !!(window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches);
    } catch (_) {
      return false;
    }
  }

  function loadFont() {
    try {
      var face = new FontFace(FONT_NAME, 'url(' + chrome.runtime.getURL('ui/patrick-hand-regular.woff2') + ')');
      document.fonts.add(face);
      var p = face.load();
      if (p && p.catch) p.catch(function () {});
    } catch (_) {
      // Font failed: the stack falls back to Patrick Hand, Bradley Hand, cursive.
    }
  }

  function installTheme(shadowRoot) {
    if (!shadowRoot || themeRoot === shadowRoot) return;
    var style = document.createElement('style');
    style.textContent = THEME_CSS;
    shadowRoot.appendChild(style);
    themeRoot = shadowRoot;
  }

  function halt() {
    if (!state) return;
    if (state.raf) cancelAnimationFrame(state.raf);
    if (state.showTimer) clearTimeout(state.showTimer);
    if (state.textTimer) clearTimeout(state.textTimer);
    state.raf = state.showTimer = state.textTimer = 0;
    state.halted = true;
  }

  function stop() {
    if (!state) return;
    halt();
    var w = state.refs.wrap;
    if (w && w.parentNode) w.parentNode.removeChild(w);
    state = null;
  }

  function frame(now) {
    var st = state;
    if (!st || st.halted) return;
    st.raf = 0;
    advance(st.sim, now);
    render(st);
    st.raf = requestAnimationFrame(frame);
  }

  function scheduleText(st, index) {
    if (index >= LINES.length - 1) return; // stays on the last line
    st.textTimer = setTimeout(function () {
      st.refs.text.classList.add('leko-snail-fading');
      st.textTimer = setTimeout(function () {
        st.refs.text.textContent = LINES[index + 1];
        st.refs.text.classList.remove('leko-snail-fading');
        scheduleText(st, index + 1);
      }, FADE_MS);
    }, STEP_MS - FADE_MS);
  }

  function begin(st) {
    st.halted = false;
    st.refs.wrap.classList.remove('leko-snail-on');
    st.refs.text.textContent = LINES[0];
    st.refs.text.classList.remove('leko-snail-fading');
    st.showTimer = setTimeout(function () { st.refs.wrap.classList.add('leko-snail-on'); }, DELAY_MS);
    scheduleText(st, 0);
    if (!st.still) st.raf = requestAnimationFrame(frame);
  }

  // mount(shadowRoot, container): idempotent. A repeat call restarts the text and the delay
  // on the one existing loader; it never builds a second snail or a second loop.
  function mount(shadowRoot, container) {
    installTheme(shadowRoot);
    if (state && state.refs.wrap.parentNode === container) {
      halt();
      begin(state);
      return state.refs.wrap;
    }
    stop();
    loadFont();
    var refs = {};
    var ui = buildUi(refs);
    container.appendChild(ui);
    var still = reducedMotion();
    state = { refs: refs, sim: still ? staticSim() : createSim(), still: still, raf: 0, showTimer: 0, textTimer: 0, halted: false };
    render(state);
    begin(state);
    return ui;
  }

  window.__LEKO_SNAIL__ = {
    mount: mount, stop: stop, halt: halt, installTheme: installTheme,
    isMounted: function () { return !!state; },
    wrap: wrap, glideTransforms: glideTransforms, markTransform: markTransform,
    createSim: createSim, advance: advance, puffFrame: puffFrame, staticSim: staticSim,
    paths: P, lines: LINES,
    timing: { delayMs: DELAY_MS, stepMs: STEP_MS, fadeMs: FADE_MS, dtMax: DT_MAX, speed: SPEED, span: SPAN, pool: POOL, spawnEvery: SPAWN_EVERY }
  };
})();
