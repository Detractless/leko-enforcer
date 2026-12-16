// Time-left pill: a thin floating pill (84x28 px) on a page whose site has a daily time limit.
// It shows m:ss with a bar under the text that empties (red under 1:00), counts down on its own
// each second while the tab is visible, takes the daemon's number again every 10 s (asked
// through the background worker, which alone can reach 127.0.0.1) and, at zero, asks the worker
// for the block page. Any missing, negative or non-number answer hides the pill. Dragging and
// the saved spot live in pill-drag.js. Pure helpers are exported for the headless tests.
(function (root) {
  'use strict';
  const HOST_ID = '__leko_countdown_host__';
  const LOW_SECONDS = 60;
  const SYNC_SECONDS = 10;
  const IDLE_SYNC_SECONDS = 30;
  const HOST_CSS = 'all:initial;position:fixed;width:84px;height:28px;z-index:2147483647;pointer-events:none;';
  const FALLBACK_SPOT = 'right:16px;bottom:16px;'; // used only when no pill-drag controller is given
  const CSS = '.pill{position:relative;box-sizing:border-box;width:84px;height:28px;border-radius:14px;overflow:hidden;' +
    'background:rgba(17,17,17,.82);box-shadow:0 2px 10px rgba(0,0,0,.35);display:grid;place-items:center;' +
    'pointer-events:auto;cursor:grab;touch-action:none;user-select:none;-webkit-user-select:none;outline:none}' +
    '.pill:focus-visible{box-shadow:0 0 0 2px #98af91,0 2px 10px rgba(0,0,0,.35)}' +
    '.pill:active{cursor:grabbing}' +
    '.time{font:13px/1 -apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,Helvetica,Arial,sans-serif;' +
    'color:#fff;font-variant-numeric:tabular-nums;letter-spacing:.02em;margin-bottom:3px}' +
    '.track{position:absolute;left:10px;right:10px;bottom:5px;height:3px;border-radius:2px;background:rgba(242,242,242,.18)}' +
    '.bar{height:100%;border-radius:2px;background:#98af91;transition:width .95s linear,background .3s}' +
    '.pill.low .bar{background:#e0827d}';

  // 42 -> "0:42", 725 -> "12:05": seconds always take two digits.
  function formatTime(seconds) {
    const total = Math.max(0, Math.floor(seconds));
    const rest = total % 60;
    return Math.floor(total / 60) + ':' + (rest < 10 ? '0' : '') + rest;
  }

  // Share of the bar still filled: 1 at the limit, 0 at zero.
  function barShare(left, limit) {
    return limit > 0 ? Math.min(1, Math.max(0, left / limit)) : 0;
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
      const shadow = host.attachShadow({ mode: 'open' });
      const style = doc.createElement('style');
      style.textContent = CSS;
      const pill = doc.createElement('div');
      pill.className = 'pill';
      pill.setAttribute('role', 'timer');
      pill.setAttribute('aria-label', 'Time left on this site');
      const time = doc.createElement('span');
      time.className = 'time';
      const track = doc.createElement('div');
      track.className = 'track';
      const bar = doc.createElement('div');
      bar.className = 'bar';
      track.appendChild(bar);
      pill.appendChild(time); pill.appendChild(track);
      shadow.appendChild(style); shadow.appendChild(pill);
      (doc.body || doc.documentElement).appendChild(host);
      parts = { host, pill, bar, time };
      if (deps.pillDrag) deps.pillDrag.bind(host, pill);
    }

    function render() {
      if (!state) return;
      if (!parts || doc.getElementById(HOST_ID) !== parts.host) build();
      parts.time.textContent = formatTime(state.left);
      parts.bar.style.width = (barShare(state.left, state.limit) * 100).toFixed(1) + '%';
      parts.pill.className = state.left < LOW_SECONDS ? 'pill low' : 'pill';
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

    function sync() {
      sinceSync = 0;
      const mine = ++seq;
      let asked;
      try { asked = Promise.resolve(deps.send({ type: 'LEKO_TIME_LEFT', domain: deps.hostname() })); } catch (e) { asked = Promise.reject(e); }
      asked.then((reply) => mine === seq && apply(cleanReply(reply)), () => mine === seq && apply(null));
    }

    function tick() {
      timer = deps.setTimeout(tick, 1000);
      if (deps.href() !== href) { href = deps.href(); sync(); return; } // in-page move: same host element, new answer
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
      sync();
      timer = deps.setTimeout(tick, 1000);
    }

    return { start, sync, tick, apply, current: () => state };
  }

  const api = { HOST_ID, formatTime, barShare, cleanReply, nextState, createCountdown };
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
  root.addEventListener('popstate', () => countdown.sync());
  countdown.start();
})(typeof globalThis !== 'undefined' ? globalThis : this);
