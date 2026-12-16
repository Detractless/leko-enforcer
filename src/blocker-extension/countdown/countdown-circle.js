// Time-left circle: a small disc in the bottom-right corner of a page whose site has a daily
// time limit. It shows m:ss with a ring that empties, counts down on its own each second while
// the tab is visible, takes the daemon's number again every 10 s (asked through the background
// worker, which alone can reach 127.0.0.1) and, at zero, asks the worker for the block page.
// Any missing, negative or non-number answer hides the circle. Pure helpers are exported for
// the headless tests in tests/js/countdown-circle.test.mjs.
(function (root) {
  'use strict';
  const HOST_ID = '__leko_countdown_host__';
  const SVG_NS = 'http://www.w3.org/2000/svg';
  const RADIUS = 24;
  const CIRCUMFERENCE = 2 * Math.PI * RADIUS;
  const LOW_SECONDS = 60;
  const SYNC_SECONDS = 10;
  const IDLE_SYNC_SECONDS = 30;
  const HOST_CSS = 'all:initial;position:fixed;right:16px;bottom:16px;width:56px;height:56px;' +
    'z-index:2147483647;pointer-events:none;';
  const CSS = '.disc{position:relative;width:56px;height:56px;border-radius:50%;' +
    'background:rgba(17,17,17,.82);box-shadow:0 4px 14px rgba(0,0,0,.35);display:grid;place-items:center;pointer-events:none}' +
    'svg{position:absolute;inset:0;transform:rotate(-90deg)}' +
    '.track{fill:none;stroke:rgba(242,242,242,.18);stroke-width:4}' +
    '.ring{fill:none;stroke:#98af91;stroke-width:4;stroke-linecap:round;transition:stroke-dashoffset .95s linear,stroke .3s}' +
    '.disc.low .ring{stroke:#e0827d}' +
    '.time{position:relative;font:17px/1 -apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,Helvetica,Arial,sans-serif;' +
    'color:#fff;font-variant-numeric:tabular-nums;letter-spacing:.02em}';

  // 42 -> "0:42", 725 -> "12:05": seconds always take two digits.
  function formatTime(seconds) {
    const total = Math.max(0, Math.floor(seconds));
    const rest = total % 60;
    return Math.floor(total / 60) + ':' + (rest < 10 ? '0' : '') + rest;
  }

  // Dash offset of the ring: 0 (full) at the limit, the whole circumference (empty) at zero.
  function ringOffset(left, limit) {
    const share = limit > 0 ? Math.min(1, Math.max(0, left / limit)) : 0;
    return CIRCUMFERENCE * (1 - share);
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

  // deps: document, send(message) -> Promise, setTimeout, clearTimeout, hostname(), href(), visible().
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
      removeHost(); // never two circles: a host left by an earlier injection goes first
      const host = doc.createElement('div');
      host.id = HOST_ID;
      host.style.cssText = HOST_CSS;
      const shadow = host.attachShadow({ mode: 'open' });
      const style = doc.createElement('style');
      style.textContent = CSS;
      const disc = doc.createElement('div');
      disc.className = 'disc';
      const svg = doc.createElementNS(SVG_NS, 'svg');
      svg.setAttribute('viewBox', '0 0 56 56');
      const track = doc.createElementNS(SVG_NS, 'circle');
      const ring = doc.createElementNS(SVG_NS, 'circle');
      track.setAttribute('class', 'track');
      ring.setAttribute('class', 'ring');
      for (const c of [track, ring]) {
        c.setAttribute('cx', '28'); c.setAttribute('cy', '28'); c.setAttribute('r', String(RADIUS));
      }
      ring.setAttribute('stroke-dasharray', CIRCUMFERENCE.toFixed(2));
      const time = doc.createElement('span');
      time.className = 'time';
      svg.appendChild(track); svg.appendChild(ring);
      disc.appendChild(svg); disc.appendChild(time);
      shadow.appendChild(style); shadow.appendChild(disc);
      (doc.body || doc.documentElement).appendChild(host);
      parts = { host, disc, ring, time };
    }

    function render() {
      if (!state) return;
      if (!parts || doc.getElementById(HOST_ID) !== parts.host) build();
      parts.time.textContent = formatTime(state.left);
      parts.ring.setAttribute('stroke-dashoffset', ringOffset(state.left, state.limit).toFixed(2));
      parts.disc.className = state.left < LOW_SECONDS ? 'disc low' : 'disc';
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

  const api = { HOST_ID, formatTime, ringOffset, cleanReply, nextState, createCountdown };
  if (typeof module !== 'undefined' && module.exports) { module.exports = api; return; }
  if (!root.document || !root.chrome || !root.chrome.runtime || root.top !== root) return;
  if (root.__lekoCountdown) return;
  root.__lekoCountdown = true;
  const send = (message) => new Promise((resolve, reject) => {
    root.chrome.runtime.sendMessage(message, (reply) => {
      if (root.chrome.runtime.lastError) reject(new Error(root.chrome.runtime.lastError.message)); else resolve(reply);
    });
  });
  const countdown = createCountdown({
    document: root.document, send,
    setTimeout: (fn, ms) => root.setTimeout(fn, ms), clearTimeout: (id) => root.clearTimeout(id),
    hostname: () => root.location.hostname, href: () => root.location.href,
    visible: () => root.document.visibilityState === 'visible',
  });
  root.document.addEventListener('visibilitychange', () => { if (root.document.visibilityState === 'visible') countdown.sync(); });
  root.addEventListener('popstate', () => countdown.sync());
  countdown.start();
})(typeof globalThis !== 'undefined' ? globalThis : this);
