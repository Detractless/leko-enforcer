// Time-left notch: a 64x64 px square tab that hugs one window edge on a page whose site has a
// daily time limit. It stacks the LEKO mark, a hairline and the time upright on every edge, with
// curved shoulders that melt it into the edge and a faint light outline so it shows on dark pages.
// It shows minutes and seconds up to 99:59 and hours to one decimal above that, counts down on its
// own each second while the tab is visible, checks the daemon's number every 10 s (asked through
// the background worker, which alone can reach 127.0.0.1) and, at zero, asks the worker for the
// block page. On the same page a check may lower the time but never raise it, so an old saved
// count cannot make it jump back up; a new page load or in-page move takes the daemon's number as
// it is. Any missing, negative or non-number answer hides it. The edge, dragging and the saved
// spot live in pill-drag.js, which sets the host's data-edge. Pure helpers are exported for the
// headless tests.
(function (root) {
  'use strict';
  const HOST_ID = '__leko_countdown_host__';
  const SYNC_SECONDS = 10;
  const IDLE_SYNC_SECONDS = 30;
  const HOST_CSS = 'all:initial;position:fixed;width:88px;height:64px;z-index:2147483647;pointer-events:none;';
  const FALLBACK_SPOT = 'right:16px;bottom:0;'; // used only when no pill-drag controller is given
  const FILL = '#151515';
  const shoulder = (at) => 'background:radial-gradient(circle at ' + at + ',transparent 11.5px,' + FILL + ' 12px)';
  // Per edge: the square notch box, then its two shoulders (12 px curves on either side, flush with the edge).
  const EDGE_CSS = {
    top: ['left:12px;top:0;width:64px;height:64px;border-radius:0 0 12px 12px',
      'left:-12px;top:0;' + shoulder('0 100%'), 'right:-12px;top:0;' + shoulder('100% 100%')],
    bottom: ['left:12px;bottom:0;width:64px;height:64px;border-radius:12px 12px 0 0',
      'left:-12px;bottom:0;' + shoulder('0 0'), 'right:-12px;bottom:0;' + shoulder('100% 0')],
    right: ['right:0;top:12px;width:64px;height:64px;border-radius:12px 0 0 12px',
      'right:0;top:-12px;' + shoulder('0 0'), 'right:0;bottom:-12px;' + shoulder('0 100%')],
    left: ['left:0;top:12px;width:64px;height:64px;border-radius:0 12px 12px 0',
      'left:0;top:-12px;' + shoulder('100% 0'), 'left:0;bottom:-12px;' + shoulder('100% 100%')],
  };
  const EDGE_RULES = Object.keys(EDGE_CSS).map((edge) => {
    const at = ':host([data-edge=' + edge + ']) .pill';
    const [box, before, after] = EDGE_CSS[edge];
    return at + '{' + box + '}' + at + '::before{' + before + '}' + at + '::after{' + after + '}';
  }).join('');
  const CSS = '.pill{position:absolute;box-sizing:border-box;background:' + FILL + ';display:flex;flex-direction:column;' +
    'align-items:center;justify-content:center;gap:4px;' +
    'filter:drop-shadow(0 0 .6px rgba(255,255,255,.75)) drop-shadow(0 2px 6px rgba(0,0,0,.35));' +
    'pointer-events:auto;cursor:grab;touch-action:none;user-select:none;-webkit-user-select:none;outline:none}' +
    '.pill:focus-visible{outline:2px solid #98af91;outline-offset:2px}' +
    '.pill:active{cursor:grabbing}' +
    '.pill::before,.pill::after{content:"";position:absolute;width:12px;height:12px}' +
    '.brand{font:11px/1 -apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,Helvetica,Arial,sans-serif;font-weight:700;' +
    'color:rgba(255,255,255,.74);letter-spacing:.14em}' +
    '.rule{width:40px;height:1px;background:rgba(255,255,255,.34)}' +
    '.time{font:600 13px/1 -apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,Helvetica,Arial,sans-serif;' +
    'color:#fff;font-variant-numeric:tabular-nums;letter-spacing:.02em}' + EDGE_RULES;

  // 42 -> "0:42", 725 -> "12:05", 5999 -> "99:59", 6000 -> "1.7h": over 99 minutes shows hours to one decimal.
  function formatTime(seconds) {
    const total = Math.max(0, Math.floor(seconds));
    if (total >= 100 * 60) return (total / 3600).toFixed(1) + 'h';
    const rest = total % 60;
    return Math.floor(total / 60) + ':' + (rest < 10 ? '0' : '') + rest;
  }

  // The daemon's answer as { left, limit }, or null for anything that is not two good numbers.
  function cleanReply(reply) {
    if (!reply || typeof reply !== 'object') return null;
    const left = reply.seconds_left;
    const limit = reply.limit_seconds;
    const good = (n) => typeof n === 'number' && Number.isFinite(n);
    if (!good(left) || !good(limit) || left < 0 || limit <= 0) return null;
    return { left: Math.floor(left), limit: Math.floor(limit) };
  }

  // One second of local counting: only a visible tab with time left loses a second.
  function nextState(state, visible) {
    if (!state || !visible || state.left <= 0) return state;
    return { left: state.left - 1, limit: state.limit };
  }

  // The state after a daemon reply. A fresh look (page load, in-page move) takes the reply as it is;
  // a routine check under the same limit keeps the local count when the reply would raise it.
  function mergeReply(state, reply, fresh) {
    if (fresh || !state || !reply || reply.limit !== state.limit || reply.left <= state.left) return reply;
    return state;
  }

  // deps: document, send(message) -> Promise, setTimeout, clearTimeout, hostname(), href(), visible(),
  // and optionally pillDrag (from pill-drag.js) which places the pill and keeps its saved spot.
  function createCountdown(deps) {
    const doc = deps.document;
    let state = null;
    let parts = null;
    let seq = 0;
    let sinceSync = 0;
    let href = deps.href();
    let timer = null;

    function removeHost() {
      const old = doc.getElementById(HOST_ID);
      if (old && old.parentNode) old.parentNode.removeChild(old);
      parts = null;
    }

    function build() {
      removeHost(); // never two pills: a host left by an earlier injection goes first
      const host = doc.createElement('div');
      host.id = HOST_ID;
      host.style.cssText = HOST_CSS + (deps.pillDrag ? '' : FALLBACK_SPOT);
      host.setAttribute('data-edge', 'bottom');
      const shadow = host.attachShadow({ mode: 'open' });
      const style = doc.createElement('style');
      style.textContent = CSS;
      const pill = doc.createElement('div');
      pill.className = 'pill';
      pill.setAttribute('role', 'timer');
      pill.setAttribute('aria-label', 'Time left on this site');
      const brand = doc.createElement('span');
      brand.className = 'brand';
      brand.textContent = 'LEKO';
      brand.setAttribute('aria-hidden', 'true');
      const rule = doc.createElement('span');
      rule.className = 'rule';
      rule.setAttribute('aria-hidden', 'true');
      const time = doc.createElement('span');
      time.className = 'time';
      pill.appendChild(brand);
      pill.appendChild(rule);
      pill.appendChild(time);
      shadow.appendChild(style); shadow.appendChild(pill);
      (doc.body || doc.documentElement).appendChild(host);
      parts = { host, pill, time };
      if (deps.pillDrag) deps.pillDrag.bind(host, pill);
    }

    function render() {
      if (!state) return;
      if (!parts || doc.getElementById(HOST_ID) !== parts.host) build();
      parts.time.textContent = formatTime(state.left);
    }

    function timeUp() {
      try { Promise.resolve(deps.send({ type: 'LEKO_TIME_UP' })).catch(() => {}); } catch (e) { /* ignore */ }
    }

    function apply(next) {
      state = next;
      if (!next) { removeHost(); return; }
      render();
      if (next.left === 0) timeUp();
    }

    function sync(fresh) {
      sinceSync = 0;
      const mine = ++seq;
      let asked;
      try { asked = Promise.resolve(deps.send({ type: 'LEKO_TIME_LEFT', domain: deps.hostname() })); } catch (e) { asked = Promise.reject(e); }
      asked.then((reply) => mine === seq && apply(mergeReply(state, cleanReply(reply), fresh === true)), () => mine === seq && apply(null));
    }

    function tick() {
      timer = deps.setTimeout(tick, 1000);
      if (deps.href() !== href) { href = deps.href(); sync(true); return; } // in-page move: same host element, new answer
      if (!deps.visible()) return;
      sinceSync += 1;
      if (state && state.left > 0) {
        state = nextState(state, true);
        render();
        if (state.left === 0) timeUp();
      }
      if (sinceSync >= (state ? SYNC_SECONDS : IDLE_SYNC_SECONDS)) sync();
    }

    function start() {
      if (timer !== null) deps.clearTimeout(timer);
      sync(true);
      timer = deps.setTimeout(tick, 1000);
    }

    return { start, sync, tick, apply, current: () => state };
  }

  const api = { HOST_ID, formatTime, cleanReply, nextState, mergeReply, createCountdown };
  if (typeof module !== 'undefined' && module.exports) { module.exports = api; return; }
  if (!root.document || !root.chrome || !root.chrome.runtime || root.top !== root) return;
  if (root.__lekoCountdown) return;
  root.__lekoCountdown = true;
  const send = (message) => new Promise((resolve, reject) => {
    root.chrome.runtime.sendMessage(message, (reply) => {
      if (root.chrome.runtime.lastError) reject(new Error(root.chrome.runtime.lastError.message)); else resolve(reply);
    });
  });
  const dragApi = root.LekoPillDrag; // loaded just before this file (see manifest.json)
  const pillDrag = dragApi ? dragApi.createPillDrag({
    window: root, hostname: root.location.hostname,
    storage: root.chrome.storage && root.chrome.storage.local,
  }) : null;
  const countdown = createCountdown({
    document: root.document, send, pillDrag,
    setTimeout: (fn, ms) => root.setTimeout(fn, ms), clearTimeout: (id) => root.clearTimeout(id),
    hostname: () => root.location.hostname, href: () => root.location.href,
    visible: () => root.document.visibilityState === 'visible',
  });
  root.document.addEventListener('visibilitychange', () => { if (root.document.visibilityState === 'visible') countdown.sync(); });
  root.addEventListener('popstate', () => countdown.sync(true));
  countdown.start();
})(typeof globalThis !== 'undefined' ? globalThis : this);
