(function () {
  const pill = document.getElementById('pill');
  const bars = document.getElementById('bars');
  const label = document.getElementById('label');
  const card = document.getElementById('card');
  const cardScroll = document.getElementById('card-scroll');
  const cardClose = document.getElementById('card-close');
  const cardUser = document.getElementById('card-user');
  const cardQuery = document.getElementById('card-query');
  const cardBody = document.getElementById('card-body');
  const cardTable = document.getElementById('card-table');
  const cardHead = document.getElementById('card-head');
  const cardRows = document.getElementById('card-rows');
  const WIDTHS = {
    idle: 54, timer: 68, blocked: 92, listening: 112, held: 112,
    thinking: 82, speaking: 112, stopped: 112, error: 92
  };
  const BAR_COUNTS = { listening: 7, held: 7, speaking: 7, stopped: 7 };
  const REACTIVE_STATES = { listening: true, held: true, speaking: true };
  const WEIGHTS_7 = [0.56, 0.81, 0.92, 1.0, 0.92, 0.81, 0.56];
  let moveMode = false, keyboardMove = false;
  let state = 'idle', timerText = '', localTimer = null, hovered = false;
  let targetLevel = 0, smoothLevel = 0, lastLevelAt = 0;
  let cardActive = false, cardHovered = false, cardSpeaking = false, cardTextDone = true, cardSpeechDone = true, holdSpokenPill = false;
  let cardCollapseTimer = null, cardSpeechGraceTimer = null, cardDismissTimer = null;
  let streamTokens = [], streamRawText = '', streamMode = 'word', streamIdx = 0, streamTimer = null, streamStartTimer = null;
  const QUERY_PREVIEW_CHARS = 105;
  const CHEVRON_DOWN = '<svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"><path d="M2 4l4 4 4-4"/></svg>';
  const CHEVRON_UP = '<svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round"><path d="M2 8l4-4 4 4"/></svg>';
  let queryFull = '', queryExpanded = false;
  for (let i = 0; i < 7; i += 1) {
    const bar = document.createElement('span');
    bar.className = 'bar';
    bar.style.setProperty('--bar-index', i);
    bars.appendChild(bar);
  }
  const barEls = Array.from(bars.children);
  function clearCardTimers() {
    clearTimeout(cardCollapseTimer); cardCollapseTimer = null;
    clearTimeout(cardSpeechGraceTimer); cardSpeechGraceTimer = null;
    clearTimeout(streamTimer); streamTimer = null;
    clearTimeout(streamStartTimer); streamStartTimer = null;
  }
  function canDismissOutside() { return cardActive && cardSpeechDone && cardTextDone; }
  function scheduleCollapse(ms) { clearTimeout(cardCollapseTimer); cardCollapseTimer = setTimeout(function () { if (!cardHovered) { dismissCard(); } }, ms); }
  function maybeScheduleCollapse(ms) { if (canDismissOutside() && !cardHovered) { scheduleCollapse(ms); } }
  function tokenWeight(token) {
    const t = token.trim();
    const letters = t.replace(/[^a-zA-Z]/g, '').length;
    const digits = t.replace(/[^0-9]/g, '').length;
    const pause = /[.!?]$/.test(t) ? 4.2 : /[,;:]$/.test(t) ? 2.0 : 0;
    return 1.6 + letters + digits * 2.2 + pause;
  }
  function tokenizeStream(text) {
    return ((text || '').match(/\S+\s*/g) || []).map(function (t) { return { text: t, weight: tokenWeight(t) }; });
  }
  function resolveWordStarts(rem, startedAt, durationMs, timingsMs) {
    if (Array.isArray(timingsMs) && timingsMs.length > 0 && streamIdx === 0) {
      return rem.map(function (_, idx) {
        if (timingsMs.length === rem.length) { return startedAt + timingsMs[idx]; }
        const src = (rem.length > 1 ? idx / (rem.length - 1) : 0) * (timingsMs.length - 1);
        const lo = Math.floor(src), hi = Math.min(timingsMs.length - 1, lo + 1);
        return startedAt + timingsMs[lo] + (timingsMs[hi] - timingsMs[lo]) * (src - lo);
      });
    }
    const totalWeight = rem.reduce(function (sum, tok) { return sum + tok.weight; }, 0) || 1;
    const targetMs = durationMs > 0 ? Math.max(250, durationMs) : totalWeight * 48;
    let acc = 0;
    return rem.map(function (tok) { const ms = (acc / totalWeight) * targetMs; acc += tok.weight; return startedAt + ms; });
  }
  function resolveDeadlines(rem, startedAt, durationMs, timingsMs) {
    const wordStarts = resolveWordStarts(rem, startedAt, durationMs, timingsMs);
    if (streamMode !== 'letter' || streamIdx !== 0) { return wordStarts; }
    const chars = [], deadlines = [];
    for (let i = 0; i < rem.length; i += 1) {
      const wStart = wordStarts[i];
      const wEnd = i + 1 < rem.length
        ? Math.max(wStart + 25, wordStarts[i + 1])
        : Math.max(wStart + Math.max(90, rem[i].text.length * 42), startedAt + (durationMs || 0));
      const parts = Array.from(rem[i].text);
      parts.forEach(function (ch, c) {
        chars.push({ text: ch, weight: 1 });
        deadlines.push(wStart + (c / Math.max(1, parts.length)) * (wEnd - wStart));
      });
    }
    streamTokens = chars;
    return deadlines;
  }
  function startTokenStream(durationMs, timingsMs) {
    clearTimeout(streamStartTimer); streamStartTimer = null;
    clearTimeout(streamTimer); streamTimer = null;
    if (streamIdx >= streamTokens.length) { cardTextDone = true; maybeScheduleCollapse(3500); return; }
    const rem = streamTokens.slice(streamIdx);
    const deadlines = resolveDeadlines(rem, performance.now(), durationMs, timingsMs);
    const baseIdx = streamIdx;
    function tick() {
      streamTimer = null;
      if (!cardActive) { return; }
      const now = performance.now();
      while (streamIdx < streamTokens.length && deadlines[streamIdx - baseIdx] <= now + 4) { streamIdx += 1; }
      cardBody.textContent = streamTokens.slice(0, streamIdx).map(function (t) { return t.text; }).join('');
      syncCardFade();
      if (streamIdx >= streamTokens.length) { cardTextDone = true; maybeScheduleCollapse(3500); return; }
      streamTimer = setTimeout(tick, Math.max(8, Math.round(deadlines[streamIdx - baseIdx] - now)));
    }
    tick();
  }
  function streamText(text, durationMs, timingsMs, mode) {
    clearTimeout(streamTimer); streamTimer = null; clearTimeout(streamStartTimer); streamStartTimer = null;
    streamRawText = text || '';
    streamMode = mode || (window.__leko_config && window.__leko_config.revealMode) || 'word';
    streamTokens = tokenizeStream(streamRawText); streamIdx = 0; cardBody.textContent = '';
    if (!streamTokens.length) { cardTextDone = true; return; }
    cardTextDone = false;
    if (durationMs > 0 || (Array.isArray(timingsMs) && timingsMs.length > 0)) { startTokenStream(durationMs, timingsMs); return; }
    streamStartTimer = setTimeout(function () { streamStartTimer = null; if (cardActive && !cardTextDone && !streamTimer) { startTokenStream(0); } }, 20);
  }
  function finishStreaming() {
    clearTimeout(streamStartTimer); streamStartTimer = null;
    if (cardTextDone) { return; }
    if (streamIdx >= streamTokens.length) { cardTextDone = true; return; }
    startTokenStream(Math.min(260, (streamTokens.length - streamIdx) * (streamMode === 'letter' ? 12 : 45)));
  }
  function renderTable(columns, rows) {
    cardHead.innerHTML = ''; cardRows.innerHTML = '';
    if (!Array.isArray(rows) || rows.length === 0) { cardTable.hidden = true; return; }
    if (Array.isArray(columns) && columns.length > 0) {
      const tr = document.createElement('tr');
      columns.forEach(function (col) { const th = document.createElement('th'); th.textContent = String(col); tr.appendChild(th); });
      cardHead.appendChild(tr);
    }
    rows.forEach(function (row) {
      if (!Array.isArray(row)) { return; }
      const tr = document.createElement('tr');
      row.forEach(function (cell) { const td = document.createElement('td'); td.textContent = String(cell); tr.appendChild(td); });
      cardRows.appendChild(tr);
    });
    cardTable.hidden = false;
  }
  function syncCardFade() {
    if (!cardScroll || card.hidden) { return; }
    const atTop = cardScroll.scrollTop <= 1, atBottom = cardScroll.scrollTop + cardScroll.clientHeight >= cardScroll.scrollHeight - 1;
    card.classList.toggle('at-top', atTop);
    card.classList.toggle('at-bottom', atBottom);
  }
  if (cardScroll) { cardScroll.addEventListener('scroll', syncCardFade); }
  function revealCardWhenReady() {
    const start = performance.now();
    function step() {
      if (!cardActive) { return; }
      if ((window.innerWidth >= 300 && window.innerHeight >= 200) || performance.now() - start >= 120) {
        card.style.transition = 'none';
        card.style.opacity = '0';
        card.style.transform = 'translateY(6px)';
        card.hidden = false;
        void card.offsetHeight;
        requestAnimationFrame(function () {
          requestAnimationFrame(function () {
            if (cardActive) {
              card.style.transition = '';
              card.style.opacity = '';
              card.style.transform = '';
              syncCardFade();
            }
          });
        });
        return;
      }
      requestAnimationFrame(step);
    }
    requestAnimationFrame(step);
  }
  function openQueryCard(query, label) {
    const updating = card.classList.contains('is-thinking');
    clearTimeout(cardDismissTimer); cardDismissTimer = null; card.style.opacity = ''; card.style.transform = ''; card.style.pointerEvents = '';
    const wasActive = cardActive;
    clearCardTimers(); cardActive = true; cardSpeaking = false; cardSpeechDone = false;
    window.__lekoQueryPreview.set(query, updating);
    card.classList.add('is-thinking', 'has-query'); cardUser.hidden = false;
    cardBody.textContent = label || 'Thinking...'; cardTable.hidden = true;
    document.body.classList.add('has-card');
    if (!wasActive) { revealCardWhenReady(); } else { card.hidden = false; }
    if (cardScroll && !updating) { cardScroll.scrollTop = 0; }
    syncCardFade();
  }
  function openCard(event) {
    if (moveMode) { moveMode = keyboardMove = false; pill.classList.remove('move-mode'); post('move_toggle'); }
    clearTimeout(cardDismissTimer); cardDismissTimer = null; card.style.opacity = ''; card.style.transform = ''; card.style.pointerEvents = '';
    const wasActive = cardActive;
    clearCardTimers(); cardActive = true; cardSpeaking = state === 'speaking'; cardSpeechDone = false; holdSpokenPill = cardSpeaking;
    card.classList.remove('is-thinking');
    const q = event.query || window.__lekoQueryPreview.get();
    if (q) { card.classList.add('has-query'); window.__lekoQueryPreview.set(q, q === window.__lekoQueryPreview.get()); cardUser.hidden = false; }
    else { card.classList.remove('has-query'); cardUser.hidden = true; }
    document.body.classList.add('has-card');
    if (!wasActive) { revealCardWhenReady(); } else { card.hidden = false; }
    streamText(event.text || '', event.duration_ms || 0, event.word_timings_ms, event.reveal_mode);
    renderTable(event.columns || [], event.rows || []);
    if (cardScroll) { cardScroll.scrollTop = 0; }
    syncCardFade();
    if (!cardSpeaking) {
      cardSpeechGraceTimer = setTimeout(function () { cardSpeechGraceTimer = null; cardSpeechDone = true; maybeScheduleCollapse(6000); }, 400);
    }
  }
  function dismissCard() {
    if (!cardActive) { return; }
    const animateClose = holdSpokenPill && cardSpeechDone;
    clearCardTimers();
    cardActive = cardHovered = cardSpeaking = holdSpokenPill = false; cardTextDone = cardSpeechDone = true;
    card.classList.remove('is-thinking', 'has-query', 'at-top', 'at-bottom'); window.__lekoQueryPreview.set(''); cardUser.hidden = true;
    cardClose.classList.remove('is-hovered'); document.body.classList.remove('has-card'); render();
    if (!animateClose) { card.hidden = true; post('card_dismiss'); return; }
    card.style.opacity = '0'; card.style.transform = 'translateY(5px)'; card.style.pointerEvents = 'none';
    cardDismissTimer = setTimeout(function () { cardDismissTimer = null; card.hidden = true; post('card_dismiss'); }, 300);
  }
  function render() {
    const visualState = holdSpokenPill && cardActive && cardSpeechDone && (state === 'idle' || state === 'timer') ? 'speaking' : state;
    pill.className = 'leko-pill state-' + visualState + (hovered ? ' is-hovered' : '') + (moveMode ? ' move-mode' : '');
    const count = BAR_COUNTS[visualState] || 0;
    barEls.forEach((bar, index) => {
      bar.style.display = index < count ? 'block' : 'none';
      if (!REACTIVE_STATES[state]) { bar.style.height = '2.5px'; bar.style.opacity = '0.9'; }
    });
    if (state === 'timer') { label.textContent = timerText; }
    else if (state === 'blocked' || state === 'error') { label.textContent = state === 'blocked' ? 'Blocked' : 'Error'; }
    else { label.textContent = ''; }
  }
  function animateBars(now) {
    if (REACTIVE_STATES[state]) {
      if (now - lastLevelAt > 240) { targetLevel = 0; }
      const rate = targetLevel > smoothLevel ? 0.42 : 0.34;
      smoothLevel += (targetLevel - smoothLevel) * rate;
      const t = now / 1000;
      const amp = Math.max(0.05 + 0.03 * Math.sin(t * 2.2), smoothLevel);
      for (let i = 0; i < barEls.length; i += 1) {
        const jitter = smoothLevel > 0.03 ? (0.66 + 0.34 * (0.5 + 0.5 * Math.sin(t * 13 + i * 1.9))) : 1.0;
        const height = 2.5 + amp * 9.0 * WEIGHTS_7[i] * jitter;
        barEls[i].style.height = Math.max(2.5, Math.min(11.5, height)).toFixed(1) + 'px';
        barEls[i].style.opacity = (0.48 + 0.52 * Math.min(1, amp * 1.1)).toFixed(2);
      }
    } else { targetLevel = smoothLevel = 0; }
    requestAnimationFrame(animateBars);
  }
  requestAnimationFrame(animateBars);
  function setState(next, text) {
    if (localTimer) { clearTimeout(localTimer); localTimer = null; }
    state = next;
    if (text !== undefined && next === 'timer') { timerText = text; }
    if (moveMode && ['held', 'listening', 'thinking', 'speaking'].includes(next)) { post(keyboardMove ? 'move_key_interrupt' : 'move_toggle'); moveMode = keyboardMove = false; }
    render();
  }
  function post(action) {
    if (window.ipc && window.ipc.postMessage) { window.ipc.postMessage(JSON.stringify({ action: action })); }
  }
  function voiceBusy() { return (state !== 'idle' && state !== 'timer') || cardActive; }
  function toggleMove(keyboard) { moveMode = !moveMode; keyboardMove = !!keyboard && moveMode; pill.classList.toggle('move-mode', moveMode); post(keyboardMove ? 'move_keyboard_start' : 'move_toggle'); }
  window.__leko_keyboard_move = function () { if (moveMode) return; if (voiceBusy()) return; toggleMove(true); };
  function restState() {
    return (window.__leko_config && window.__leko_config.quietTimer && timerText) ? 'timer' : 'idle';
  }
  function localFeedback(heldFor) {
    if (heldFor <= 200) { setState(restState()); return; }
    setState('listening');
    localTimer = setTimeout(function () { localTimer = null; if (state === 'listening') { setState('thinking'); } }, 500);
  }
  let pressedAt = 0, localPressed = false, stopPress = false;
  function flashStopped() {
    setState('stopped');
    localTimer = setTimeout(function () { localTimer = null; if (!stopPress && state === 'stopped') { setState(restState()); } }, 1200);
  }
  function releaseHold(force) {
    if (stopPress) { stopPress = false; if (!localTimer && state === 'stopped') { setState(restState()); } return; }
    if (force && !localPressed && state === 'listening') { return; }
    const heldFor = performance.now() - pressedAt;
    const wasPressed = localPressed;
    localPressed = false;
    if (state !== 'held' && !(state === 'listening' && wasPressed)) { return; }
    if (wasPressed) {
      post(heldFor <= 200 ? 'ptt_cancel' : 'ptt_end');
      localFeedback(heldFor);
    } else {
      setState(restState());
    }
  }
  pill.addEventListener('pointerdown', function (event) {
    if (event.button !== undefined && event.button !== 0) { return; }
    if (moveMode) { try { pill.setPointerCapture(event.pointerId); } catch (_) {} post('move_start'); return; }
    try { pill.setPointerCapture(event.pointerId); } catch (_) {}
    if (cardActive) { dismissCard(); }
    if (state === 'thinking' || state === 'speaking') { stopPress = true; localPressed = false; flashStopped(); post('stop'); return; }
    stopPress = false; localPressed = true; pressedAt = performance.now(); setState('held'); post('ptt_start');
  });
  pill.addEventListener('pointerup', function (event) { if (event.button !== undefined && event.button !== 0) { return; } if (moveMode) { post('move_end'); return; } releaseHold(false); });
  pill.addEventListener('pointercancel', function () { if (moveMode) { post('move_end'); return; } releaseHold(false); });
  window.addEventListener('pointerup', function (event) { if (event.button !== undefined && event.button !== 0) { return; } if (stopPress || localPressed || state === 'held') { releaseHold(false); } });
  window.addEventListener('pointercancel', function () { if (stopPress || localPressed || state === 'held') { releaseHold(false); } });
  pill.addEventListener('contextmenu', function (event) { event.preventDefault(); if (keyboardMove) return; if (voiceBusy() && !moveMode) return; toggleMove(); });
  document.addEventListener('keydown', function (event) { if (!keyboardMove) return; const keys = { ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down', Enter: 'commit', Escape: 'cancel' }; const key = keys[event.key]; if (!key) return; event.preventDefault(); post('move_key_' + key); if (key === 'commit' || key === 'cancel') { keyboardMove = moveMode = false; render(); } });
  function hitRect(el, x, y) { const r = el && el.getBoundingClientRect && el.getBoundingClientRect(); return Boolean(r && r.width > 0 && x >= r.left && x <= r.right && y >= r.top && y <= r.bottom); }
  function setCardHover(on) { if (cardHovered === on) { return; } cardHovered = on; if (on) { clearTimeout(cardCollapseTimer); cardCollapseTimer = null; post('card_hover_on'); } else { post('card_hover_off'); maybeScheduleCollapse(2000); } }
  cardClose.addEventListener('click', function (event) { event.stopPropagation(); const stop = state === 'speaking' || state === 'thinking' || cardSpeaking; dismissCard(); if (stop) { stopPress = localPressed = false; flashStopped(); post('stop'); } });
  card.addEventListener('mouseenter', function () { setCardHover(true); });
  card.addEventListener('mouseleave', function () { setCardHover(false); });
  document.addEventListener('keydown', function (event) { if (event.key === 'Escape' && cardActive) { dismissCard(); } });
  document.addEventListener('pointerdown', function (event) { if (canDismissOutside() && !card.contains(event.target) && !pill.contains(event.target)) { dismissCard(); } });
  window.addEventListener('blur', function () { if (keyboardMove) { keyboardMove = moveMode = false; post('move_key_interrupt'); render(); } if (stopPress || localPressed || state === 'held') { releaseHold(true); } if (canDismissOutside() && !cardHovered) { dismissCard(); } });
  window.__leko_on_event = function (raw) {
    let event;
    try { event = typeof raw === 'string' ? JSON.parse(raw) : raw; } catch (error) { return; }
    if (event.type === 'audio_level' && typeof event.level === 'number') {
      targetLevel = Math.max(0, Math.min(1, event.level));
      lastLevelAt = performance.now();
      return;
    }
    const rawState = event.state || event.type;
    const next = rawState === 'grace' ? 'listening' : rawState;
    if (next === 'force_release') { releaseHold(true); return; }
    if (next === 'outside_click') { if (canDismissOutside()) { dismissCard(); } return; }
    if (next === 'reply_card') {
      localPressed = false;
      if (state === 'stopped' && (stopPress || localTimer)) { return; }
      if (state !== 'speaking') { setState(restState()); }
      openCard(event);
      return;
    }
    if (next === 'card_dismiss') { dismissCard(); return; }
    if (next === 'thinking') { localPressed = false; setState('thinking'); if (event.query) { openQueryCard(event.query, event.label); } return; }
    if (next === 'hover_on' || next === 'hover_off') { hovered = next === 'hover_on'; render(); return; }
    if (next === 'card_cursor') {
      const active = cardActive && !card.hidden;
      if (active && hitRect(cardClose, event.x, event.y)) { cardClose.classList.add('is-hovered'); } else { cardClose.classList.remove('is-hovered'); }
      if (active && card.getBoundingClientRect) { setCardHover(hitRect(card, event.x, event.y)); }
      return;
    }
    if (next === 'stop' || next === 'stopped') { localPressed = false; dismissCard(); flashStopped(); return; }
    if (next === 'blocked' || next === 'error') { localPressed = false; dismissCard(); setState(next); localTimer = setTimeout(function () { setState(restState()); }, 2200); return; }
    if (next === 'timer_start') {
      timerText = event.timer || '';
      if (window.__leko_config && window.__leko_config.quietTimer && (state === 'idle' || state === 'timer')) {
        setState('timer');
      }
      return;
    }
    if (next === 'timer_stop') { timerText = ''; setState('idle'); return; }
    if (next === 'held' && !localPressed) { return; }
    if (localPressed && (state === 'held' || state === 'listening') && next === 'idle') { return; }
    if (state === 'stopped' && (stopPress || localTimer) && (next === 'idle' || next === 'speaking')) { return; }
    if (next === 'speaking') {
      localPressed = false;
      clearTimeout(cardSpeechGraceTimer); cardSpeechGraceTimer = null;
      if (cardActive) {
        cardSpeaking = true; cardSpeechDone = false; holdSpokenPill = true;
        clearTimeout(cardCollapseTimer); cardCollapseTimer = null;
        if (event.reveal_mode) { streamMode = event.reveal_mode; }
        if (streamIdx === 0 && streamRawText) { streamTokens = tokenizeStream(streamRawText); }
        if (!cardTextDone && (!streamTimer || event.duration_ms > 0 || (event.word_timings_ms && event.word_timings_ms.length))) {
          startTokenStream(event.duration_ms || 0, event.word_timings_ms);
        }
      }
      setState('speaking');
      return;
    }
    if (next === 'idle') {
      localPressed = false;
      if (cardSpeechGraceTimer) { clearTimeout(cardSpeechGraceTimer); cardSpeechGraceTimer = null; }
      if (cardActive) {
        cardSpeaking = false;
        cardSpeechDone = true;
        finishStreaming();
        maybeScheduleCollapse(3500);
      }
      setState(restState());
      return;
    }
    if (WIDTHS[next]) { setState(next, event.timer); }
  };
  render();
})();
