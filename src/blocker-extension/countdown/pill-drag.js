// Notch placement for the time-left countdown: the notch always hugs one window edge (top,
// bottom, left or right). Dragging snaps it to the edge nearest the pointer and slides it along
// that edge; the keyboard slides it too. The spot is saved per site in chrome.storage.local as
// { edge, at } where at (0..1) is how far along the edge it sits. Spots saved by the old floating
// pill ({ x, y } fractions) move to their nearest edge. A missing or broken saved value, or any
// storage error, means the default: bottom edge, at the right. Tests: tests/js/countdown-pill.test.mjs.
(function (root) {
  'use strict';
  const NOTCH_LONG = 88; // along the edge: the 64 px square notch plus a 12 px shoulder on each side
  const NOTCH_DEEP = 64; // out from the edge: the 64 px square notch
  const MARGIN = 16; // kept clear of the window corners
  const STEP = 10;
  const BIG_STEP = 50;
  const DRAG_SLOP = 3;
  const KEY_PREFIX = 'leko_pill_spot:';
  const EDGES = ['top', 'bottom', 'left', 'right'];
  const DEFAULT_SPOT = { edge: 'bottom', at: 1 };

  const siteKey = (hostname) => KEY_PREFIX + String(hostname || '').replace(/^www\./i, '').toLowerCase();
  const isFlat = (edge) => edge === 'top' || edge === 'bottom';

  // The edge closest to the point (x, y) inside a w x h box, and how far along that edge (0..1).
  function nearestEdge(x, y, w, h) {
    const gap = { top: y, bottom: h - y, left: x, right: w - x };
    const edge = EDGES.reduce((a, b) => (gap[a] <= gap[b] ? a : b));
    return { edge, at: isFlat(edge) ? x / w : y / h };
  }

  // A saved spot is { edge, at } with a known edge and at in 0..1, or an old { x, y } pair of
  // 0..1 fractions (moved to its nearest edge); anything else is null.
  function cleanSpot(value) {
    if (!value || typeof value !== 'object') return null;
    const ok = (n) => typeof n === 'number' && Number.isFinite(n) && n >= 0 && n <= 1;
    if (EDGES.includes(value.edge) && ok(value.at)) return { edge: value.edge, at: value.at };
    return ok(value.x) && ok(value.y) ? nearestEdge(value.x, value.y, 1, 1) : null;
  }

  // deps: window (innerWidth, innerHeight, addEventListener), storage (chrome.storage.local or null), hostname.
  function createPillDrag(deps) {
    const win = deps.window;
    const key = siteKey(deps.hostname);
    let host = null;
    let pill = null;
    let spot = { ...DEFAULT_SPOT }; // { edge, at }: the user's (or storage's) choice, else the default
    let pos = 0; // px from the left (top/bottom edge) or from the top (left/right edge)
    let drag = null;
    let blockClick = false;

    const size = () => ({ w: Math.max(1, Number(win.innerWidth) || 0), h: Math.max(1, Number(win.innerHeight) || 0) });
    // The px range the notch can slide over on an edge, kept MARGIN clear of both corners.
    function range(edge) {
      const s = size();
      const hi = (isFlat(edge) ? s.w : s.h) - NOTCH_LONG - MARGIN;
      return { lo: Math.min(MARGIN, Math.max(0, hi)), hi: Math.max(0, hi) };
    }

    function place() {
      const r = range(spot.edge);
      pos = r.lo + spot.at * (r.hi - r.lo);
      show();
    }

    // Put the notch on an edge at a px position along it (clamped), and remember it as a fraction.
    function moveTo(edge, at) {
      const r = range(edge);
      pos = Math.min(Math.max(at, r.lo), r.hi);
      spot = { edge, at: r.hi > r.lo ? (pos - r.lo) / (r.hi - r.lo) : 0 };
      show();
    }

    function show() {
      if (!host) return;
      const flat = isFlat(spot.edge);
      const st = host.style;
      host.setAttribute('data-edge', spot.edge);
      st.width = (flat ? NOTCH_LONG : NOTCH_DEEP) + 'px';
      st.height = (flat ? NOTCH_DEEP : NOTCH_LONG) + 'px';
      st.left = ''; st.right = ''; st.top = ''; st.bottom = '';
      st[spot.edge] = '0px';
      st[flat ? 'left' : 'top'] = Math.round(pos) + 'px';
    }

    function save() {
      try {
        const store = deps.storage;
        if (store) { const r = store.set({ [key]: spot }, () => {}); if (r && r.catch) r.catch(() => {}); }
      } catch (e) { /* storage denied or full: the spot just stays in memory */ }
    }

    function load() {
      try {
        const store = deps.storage;
        if (!store) return;
        const done = (result) => {
          const found = cleanSpot(result && result[key]);
          if (found && !drag) { spot = found; place(); }
        };
        const r = store.get(key, done);
        if (r && r.then) r.then(done, () => {});
      } catch (e) { /* unreadable: stay in the corner */ }
    }

    function onDown(e) {
      if (e.button) return; // primary button or touch only
      drag = { id: e.pointerId, sx: e.clientX, sy: e.clientY, moved: false };
      blockClick = false;
      try { pill.setPointerCapture(e.pointerId); } catch (err) { /* no capture: moves still reach the pill while over it */ }
    }

    function onMove(e) {
      if (!drag || e.pointerId !== drag.id) return;
      if (!drag.moved && Math.abs(e.clientX - drag.sx) + Math.abs(e.clientY - drag.sy) < DRAG_SLOP) return;
      drag.moved = true;
      const s = size();
      const x = Math.min(Math.max(e.clientX, 0), s.w);
      const y = Math.min(Math.max(e.clientY, 0), s.h);
      const edge = nearestEdge(x, y, s.w, s.h).edge; // snap to the closest edge, centred on the pointer
      moveTo(edge, (isFlat(edge) ? x : y) - NOTCH_LONG / 2);
    }

    function onUp(e) {
      if (!drag || e.pointerId !== drag.id) return;
      const moved = drag.moved;
      drag = null;
      try { pill.releasePointerCapture(e.pointerId); } catch (err) { /* already released */ }
      if (moved) { blockClick = true; save(); } // one save per drop, never per move
    }

    function onClick(e) {
      if (!blockClick) return;
      blockClick = false;
      e.preventDefault();
      e.stopPropagation();
    }

    // Arrows along the edge slide the notch; an arrow across it jumps to that side's edge,
    // keeping how far along it sits. Shift slides further. Home goes back to the default spot.
    function onKey(e) {
      const step = e.shiftKey ? BIG_STEP : STEP;
      const flat = isFlat(spot.edge);
      const slide = flat ? { ArrowLeft: -step, ArrowRight: step } : { ArrowUp: -step, ArrowDown: step };
      const jump = flat ? { ArrowUp: 'top', ArrowDown: 'bottom' } : { ArrowLeft: 'left', ArrowRight: 'right' };
      if (e.key === 'Home') { spot = { ...DEFAULT_SPOT }; place(); }
      else if (e.key in slide) moveTo(spot.edge, pos + slide[e.key]);
      else if (e.key in jump) { spot = { edge: jump[e.key], at: spot.at }; place(); }
      else return;
      e.preventDefault();
      save();
    }

    // Point the controller at the (new) host and pill elements; the saved spot carries over.
    function bind(newHost, newPill) {
      host = newHost;
      pill = newPill;
      pill.setAttribute('tabindex', '0');
      pill.addEventListener('pointerdown', onDown);
      pill.addEventListener('pointermove', onMove);
      pill.addEventListener('pointerup', onUp);
      pill.addEventListener('pointercancel', onUp);
      pill.addEventListener('click', onClick);
      pill.addEventListener('keydown', onKey);
      place();
    }

    if (typeof win.addEventListener === 'function') win.addEventListener('resize', place);
    load();
    return { bind, place, position: () => ({ edge: spot.edge, at: spot.at, pos }), key };
  }

  const api = { NOTCH_LONG, NOTCH_DEEP, MARGIN, siteKey, nearestEdge, cleanSpot, createPillDrag };
  if (typeof module !== 'undefined' && module.exports) { module.exports = api; return; }
  root.LekoPillDrag = api;
})(typeof globalThis !== 'undefined' ? globalThis : this);
