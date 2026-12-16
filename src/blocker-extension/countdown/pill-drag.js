// Pill placement for the time-left countdown: drag with the pointer, move with the keyboard,
// stay fully inside the window, and remember the spot per site in chrome.storage.local as two
// fractions (0..1) of the window width and height. A missing or broken saved value, or any
// storage error, means the default bottom-right corner. Tests: tests/js/countdown-pill.test.mjs.
(function (root) {
  'use strict';
  const PILL_W = 84;
  const PILL_H = 28;
  const MARGIN = 16;
  const STEP = 10;
  const BIG_STEP = 50;
  const DRAG_SLOP = 3;
  const KEY_PREFIX = 'leko_pill_spot:';

  const siteKey = (hostname) => KEY_PREFIX + String(hostname || '').replace(/^www\./i, '').toLowerCase();

  // A saved spot is exactly { x, y } with both numbers in 0..1; anything else is null.
  function cleanSpot(value) {
    if (!value || typeof value !== 'object') return null;
    const ok = (n) => typeof n === 'number' && Number.isFinite(n) && n >= 0 && n <= 1;
    return ok(value.x) && ok(value.y) ? { x: value.x, y: value.y } : null;
  }

  // deps: window (innerWidth, innerHeight, addEventListener), storage (chrome.storage.local or null), hostname.
  function createPillDrag(deps) {
    const win = deps.window;
    const key = siteKey(deps.hostname);
    let host = null;
    let pill = null;
    let spot = null; // { x, y } fractions once the user (or storage) chose a place; null = corner
    let left = 0;
    let top = 0;
    let drag = null;
    let blockClick = false;

    const size = () => ({ w: Math.max(1, Number(win.innerWidth) || 0), h: Math.max(1, Number(win.innerHeight) || 0) });
    const clamp = (v, lo, hi) => Math.min(Math.max(v, lo), Math.max(lo, hi));
    function corner() { const s = size(); return { left: s.w - PILL_W - MARGIN, top: s.h - PILL_H - MARGIN }; }

    function place() {
      const s = size();
      const base = spot ? { left: spot.x * s.w, top: spot.y * s.h } : corner();
      left = clamp(base.left, 0, s.w - PILL_W);
      top = clamp(base.top, 0, s.h - PILL_H);
      show();
    }

    function show() {
      if (!host) return;
      host.style.left = Math.round(left) + 'px';
      host.style.top = Math.round(top) + 'px';
    }

    function save() {
      const s = size();
      spot = { x: left / s.w, y: top / s.h };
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

    function moveTo(l, t) {
      const s = size();
      left = clamp(l, 0, s.w - PILL_W);
      top = clamp(t, 0, s.h - PILL_H);
      show();
    }

    function onDown(e) {
      if (e.button) return; // primary button or touch only
      drag = { id: e.pointerId, dx: e.clientX - left, dy: e.clientY - top, sx: e.clientX, sy: e.clientY, moved: false };
      blockClick = false;
      try { pill.setPointerCapture(e.pointerId); } catch (err) { /* no capture: moves still reach the pill while over it */ }
    }

    function onMove(e) {
      if (!drag || e.pointerId !== drag.id) return;
      if (!drag.moved && Math.abs(e.clientX - drag.sx) + Math.abs(e.clientY - drag.sy) < DRAG_SLOP) return;
      drag.moved = true;
      moveTo(e.clientX - drag.dx, e.clientY - drag.dy);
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

    function onKey(e) {
      const step = e.shiftKey ? BIG_STEP : STEP;
      const move = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
      if (e.key === 'Home') { const c = corner(); moveTo(c.left, c.top); }
      else if (move) moveTo(left + move[0], top + move[1]);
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
    return { bind, place, position: () => ({ left, top }), key };
  }

  const api = { PILL_W, PILL_H, MARGIN, siteKey, cleanSpot, createPillDrag };
  if (typeof module !== 'undefined' && module.exports) { module.exports = api; return; }
  root.LekoPillDrag = api;
})(typeof globalThis !== 'undefined' ? globalThis : this);
