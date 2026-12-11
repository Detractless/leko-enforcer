// What a hold, a tap and every close does to the card, the thread and the voice.
import test from 'node:test';
import assert from 'node:assert/strict';
import { actionCount, actionsFrom, click, corner, debug, mid, msg, place, replay, reply, sleep, snapshot, state, withDebugPill } from '../pill-probe.mjs';

const LONG = 'one two three four five six seven eight nine ten';
const acts = (pill, from) => actionsFrom(pill, from).filter((a) => !/^hover_|^card_dismiss$/.test(a));
const quiet = (posts) => posts.filter((p) => p !== 'card_dismiss');
const SOURCES = [['the mouse', 'down', 'up'], ['the hotkey', 'hotkey_down', 'hotkey_up']];
/** One report per op; `at(t)` finds the report for the op sent at time t. */
const book = (ops) => { const out = replay(ops); return (t) => out[ops.findIndex((o) => o.t === t)]; };
const finished = (query, text) => [
  msg(0, state('thinking', { query })), msg(10, state('speaking', { duration_ms: 300 })),
  msg(20, { type: 'reply_card', text, query, duration_ms: 300 }), msg(900, state('idle')),
];

test('a hold before any reply text cancels and starts a fresh conversation', { timeout: 60_000 }, async () => {
  for (const [name, down, up] of SOURCES) {
    const at = book([
      msg(0, state('thinking', { query: 'Old question?' })), { t: 500, op: down },
      { t: 1000, op: up }, msg(2000, state('thinking', { query: 'New question?' })), { t: 2100, op: 'query' },
    ]);
    assert.deepEqual(quiet(at(500).posts), ['stop', 'ptt_start'], `${name}: stop, then ptt_start`);
    assert.equal(at(500).card.active, false, `${name}: the card is cleared at the press`);
    assert.deepEqual(at(500).thread.earlier, [], `${name}: and so is the thread`);
    assert.ok(!quiet(at(500).posts).includes('thread_end'), `${name}: thread_end never shares a step with stop and ptt_start`);
    assert.equal(at(2000).card.query, 'New question?', `${name}: the new request opens the card`);
    assert.deepEqual(at(2000).thread.earlier, [], `${name}: with one user bubble and nothing of the old one`);
    assert.deepEqual(quiet(at(1000).posts), ['ptt_end'], `${name}: the long hold ends with ptt_end`);
  }
  // A tap right after a cancelled first question: the thread was already cleared, so no thread_end.
  const tap = book([msg(0, state('thinking', { query: 'Old question?' })), { t: 500, op: 'down' }, { t: 600, op: 'up' }]);
  assert.deepEqual(quiet(tap(600).posts), ['ptt_cancel'], 'a quick tap after the cancel only cancels');
  // The live pill, with a real mouse press on it.
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    pill.send(state('thinking', { query: 'Old question?' }));
    await sleep(300);
    const open = await snapshot(pill);
    assert.ok(open.card, 'the first question is thinking in a card');
    const sent = actionCount(pill);
    await click(pill, mid(open.capsule), 400);
    assert.deepEqual(acts(pill, sent), ['stop', 'ptt_start', 'ptt_end'], 'the press sends stop then ptt_start, the release ptt_end');
    pill.send(state('thinking', { query: 'New question?' }));
    await sleep(300);
    const fresh = await snapshot(pill);
    assert.equal(fresh.turns, 1, 'the new request is one user bubble in a new thread');
  });
});

test('a hold once reply text is visible silences the voice and continues the thread', { timeout: 60_000 }, async () => {
  const variants = [
    ['mid speech', [msg(0, state('thinking', { query: 'First?' })), msg(10, state('speaking', { duration_ms: 9000 })), msg(20, { type: 'reply_card', text: LONG, query: 'First?', duration_ms: 9000 })], 2000],
    ['finished', finished('First?', LONG), 3000],
    ['muted', [{ t: -5, op: 'mute_setting', on: true }, msg(0, state('thinking', { query: 'First?' })), msg(20, { type: 'reply_card', text: LONG, query: 'First?', duration_ms: 9000 }), msg(30, state('idle'))], 2000],
  ];
  for (const [name, setup, t] of variants) {
    for (const [source, down, up] of SOURCES) {
      const ops = [...setup, { t, op: down }, { t: t + 100, op: 'query' }, { t: t + 270, op: 'query' }, { t: t + 500, op: up }, msg(t + 1800, state('thinking', { query: 'Second?' }))];
      const at = book(ops);
      const press = at(t); const soon = at(t + 100); const done = at(t + 270); const next = at(t + 1800);
      assert.deepEqual(quiet(press.posts), ['hush', 'ptt_start'], `${name} by ${source}: hush, then ptt_start`);
      assert.ok(!quiet(press.posts).includes('stop'), `${name} by ${source}: never stop`);
      assert.equal(press.card.speaking, false, `${name} by ${source}: the voice is silent at the press`);
      assert.equal(press.card.active, true, `${name} by ${source}: the card stays open`);
      assert.equal(soon.card.active && done.card.active, true, `${name} by ${source}: every bubble stays during the hold`);
      assert.equal(done.card.body.trim(), LONG, `${name} by ${source}: the reply finished appearing within 270 ms`);
      assert.equal(next.card.query, 'Second?', `${name} by ${source}: the next request is added to the thread`);
      assert.deepEqual(next.thread.earlier, ['First?'], `${name} by ${source}: under the first turn`);
    }
  }
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    pill.send(state('thinking', { query: 'First?' }));
    pill.send(state('speaking', { duration_ms: 20000 }));
    pill.send({ type: 'reply_card', text: LONG, query: 'First?', duration_ms: 20000 });
    await sleep(600);
    const talking = await snapshot(pill);
    assert.equal(talking.state, 'speaking');
    const sent = actionCount(pill);
    await click(pill, mid(talking.capsule), 400);
    const held = await snapshot(pill);
    assert.deepEqual(acts(pill, sent), ['hush', 'ptt_start', 'ptt_end'], 'the live press sends hush then ptt_start');
    assert.ok(held.card && held.turns === 1, 'the card and its bubble stay');
    assert.notEqual(held.state, 'speaking', 'the speaking look is gone');
  });
});

test("a hold during a follow-up's thinking drops only that follow-up", { timeout: 60_000 }, async () => {
  for (const [source, down, up] of SOURCES) {
    const ops = [
      ...finished('First?', 'First answer.'),
      msg(2000, state('thinking', { query: 'Second?' })), { t: 2500, op: down }, { t: 2600, op: 'query' },
      msg(2700, { type: 'reply_card', text: 'A late answer to the second question.', query: 'Second?', duration_ms: 100 }), { t: 2900, op: 'query' },
      { t: 3000, op: up }, msg(4000, state('thinking', { query: 'Third?' })), { t: 4100, op: 'query' },
    ];
    const at = book(ops);
    assert.deepEqual(quiet(at(2500).posts), ['hush', 'ptt_start'], `${source}: hush, then ptt_start`);
    assert.ok(!at(2500).posts.includes('stop'), `${source}: never stop`);
    assert.equal(at(2600).card.query, 'First?', `${source}: the follow-up bubble is gone and the first turn is the newest`);
    assert.deepEqual(at(2600).thread.earlier, [], `${source}: nothing else was lost`);
    assert.equal(at(2600).card.active, true, `${source}: the card stays`);
    assert.equal(at(2900).card.query, 'First?', `${source}: the late reply of the cancelled follow-up never shows`);
    assert.equal(at(2900).thread.last_reply, 'First answer.', `${source}: and is not what Copy would take`);
    assert.equal(at(4100).card.query, 'Third?', `${source}: the new request takes its place`);
    assert.deepEqual(at(4100).thread.earlier, ['First?'], `${source}: under the kept first turn`);
    assert.ok(!quiet(at(3000).posts).includes('thread_end'), `${source}: no thread_end anywhere in this flow`);
    // The same words said again are a new request, even when the voice is quick to answer.
    const again = book([
      ...finished('First?', 'First answer.'),
      msg(2000, state('thinking', { query: 'Second?' })), { t: 2500, op: down }, msg(2520, state('listening')),
      { t: 2800, op: up }, msg(3000, state('thinking', { query: 'Second?' })), { t: 3100, op: 'query' },
    ]);
    assert.deepEqual([again(3100).card.query, again(3100).card.thinking], ['Second?', true], `${source}: the repeated question shows again`);
    assert.deepEqual(again(3100).thread.earlier, ['First?'], `${source}: under the kept first turn`);
    // A late reply that lands just after a short hold, before the voice has heard the hush.
    const short = book([
      ...finished('First?', 'First answer.'),
      msg(2000, state('thinking', { query: 'Second?' })), { t: 2500, op: down }, { t: 2750, op: up },
      msg(2800, { type: 'reply_card', text: 'A late answer.', query: 'Second?', duration_ms: 100 }), { t: 2900, op: 'query' },
    ]);
    assert.deepEqual([short(2900).card.query, short(2900).thread.last_reply], ['First?', 'First answer.'], `${source}: a late reply after a short hold never shows`);
  }
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const first = await reply(pill, 'First answer.', 'First?');
    pill.send(state('thinking', { query: 'Second?' }));
    await sleep(400);
    const thinking = await snapshot(pill);
    assert.equal(thinking.turns, 2, 'the follow-up is a second turn');
    const sent = actionCount(pill);
    await click(pill, mid(thinking.capsule), 400);
    await sleep(300);
    const after = await snapshot(pill);
    assert.deepEqual(acts(pill, sent), ['hush', 'ptt_start', 'ptt_end'], 'live: hush, ptt_start, then ptt_end, never stop');
    assert.equal(after.turns, 1, 'live: only the follow-up bubble was removed');
    assert.ok(after.card && after.card[3] <= first.card[3] + 2, 'live: the card is back to the first turn');
  });
});

test('a quick tap, the close half and the idle timeout all close and reset', { timeout: 120_000 }, async () => {
  const open = (extra = []) => [...finished('First?', 'First answer.'), ...extra];
  // A quick tap (200 ms or less) with a thread open.
  for (const [source, down, up] of SOURCES) {
    const at = book(open([{ t: 2000, op: down }, { t: 2150, op: up }, { t: 2300, op: 'query' }]));
    assert.deepEqual(quiet(at(2150).posts), ['ptt_cancel', 'thread_end'], `${source}: a quick tap cancels and ends the thread`);
    assert.equal(at(2300).card.active, false, `${source}: and the card is closed`);
    assert.deepEqual(at(2300).thread.earlier, [], `${source}: and the thread is empty`);
  }
  // The close half, Esc with the menu closed, an outside click, an error and the idle timeout.
  const paths = {
    'the close half': [{ t: 2000, op: 'close' }],
    'Esc': [{ t: 2000, op: 'key', key: 'cancel' }],
    'an outside click': [{ t: 2000, op: 'outside' }],
  };
  for (const [name, ops] of Object.entries(paths)) {
    const at = book(open([...ops, { t: 2200, op: 'query' }]));
    assert.deepEqual(quiet(at(2000).posts), ['thread_end'], `${name}: an idle card sends thread_end`);
    assert.equal(at(2200).card.active, false, `${name}: the card is closed`);
  }
  const busy = book([
    msg(0, state('thinking', { query: 'First?' })), msg(10, state('speaking', { duration_ms: 9000 })),
    msg(20, { type: 'reply_card', text: LONG, query: 'First?', duration_ms: 9000 }), { t: 1000, op: 'close' },
  ]);
  assert.deepEqual(quiet(busy(1000).posts), ['stop', 'thread_end'], 'a busy voice is stopped first, then the thread ends');
  const failed = book(open([msg(2000, state('error'))]));
  assert.deepEqual(quiet(failed(2000).posts), ['thread_end'], 'an error ends the thread');
  assert.equal(failed(2000).card.active, false, 'and closes the card');
  // The 30 s idle timeout, and the pointer pausing it.
  const idle = book(open([{ t: 29_000, op: 'query' }, { t: 29_900, op: 'query' }, { t: 30_900, op: 'query' }]));
  assert.equal(idle(29_900).card.active, true, 'the card is still there at 29 s');
  assert.deepEqual(quiet(idle(30_900).posts), ['thread_end'], 'after 30 s unused the thread ends');
  assert.equal(idle(30_900).card.active, false);
  const paused = book(open([{ t: 10_000, op: 'card_hover', on: true }, { t: 50_000, op: 'query' }, { t: 60_000, op: 'card_hover', on: false }, { t: 85_000, op: 'query' }, { t: 91_500, op: 'query' }]));
  assert.equal(paused(50_000).card.active, true, 'a pointer resting on the card pauses the 30 s');
  assert.equal(paused(85_000).card.active, true, 'and the 30 s start again when it leaves');
  assert.equal(paused(91_500).card.active, false, 'then the card closes');
  assert.equal(paused(91_500).next_wake, null, 'with no timer left');
  // The live pill: an outside click reaches the app behind and also closes the card.
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const s = await reply(pill, 'First answer.', 'First?');
    const away = { x: s.visible[0] + 40, y: s.visible[1] + 40 };
    const over = await debug(pill, { debug: 'mouse', kind: 'moved', ...away });
    assert.equal(over.through, true, 'a click away from the card and the pill goes straight to the app behind');
    const sent = actionCount(pill);
    const heard = await debug(pill, { debug: 'outside' });
    assert.equal(heard.heard, true, 'the outside click is heard');
    await sleep(500);
    assert.equal((await snapshot(pill)).card, null, 'and the card closes');
    assert.deepEqual(acts(pill, sent), ['thread_end'], 'with thread_end');
    // A quick tap on the live pill with a thread open.
    const again = await reply(pill, 'Another answer.', 'Another?');
    const before = actionCount(pill);
    await click(pill, mid(again.capsule), 60);
    await sleep(400);
    assert.deepEqual(acts(pill, before), ['hush', 'ptt_start', 'ptt_cancel', 'thread_end'], 'live: a quick tap cancels and ends the thread');
    assert.equal((await snapshot(pill)).card, null, 'live: the card is closed');
    const last = await reply(pill, 'Last answer.', 'Last?');
    const mark = actionCount(pill);
    await click(pill, corner(last).closePt);
    await sleep(400);
    assert.deepEqual(acts(pill, mark), ['thread_end'], 'live: the close half ends the thread');
    assert.equal((await snapshot(pill)).card, null, 'live: and the card is gone');
  });
});
