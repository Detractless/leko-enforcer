// AC-006: the reply card reveals words on time, lays out tables, wraps, scrolls and closes.
import test from 'node:test';
import assert from 'node:assert/strict';
import { msg, render, replay, state } from './pill-probe.mjs';

const words = (body) => body.trim().split(/\s+/).filter(Boolean).length;
const card = (text, extra = {}) => ({ type: 'reply_card', text, ...extra });

test('the reply card reveals, lays out tables and closes like the web card', () => {
  // Word timings drive the reveal while speaking: one word per timing.
  const timed = replay([
    msg(0, state('speaking')),
    msg(1000, card('one two three four', { word_timings_ms: [0, 100, 200, 300] })),
    { t: 1050, op: 'query' }, { t: 1150, op: 'query' }, { t: 1250, op: 'query' }, { t: 1350, op: 'query' },
  ]);
  assert.deepEqual(timed.slice(1).map((r) => words(r.card.body)), [1, 1, 2, 3, 4], 'one word per timing, on time');

  // Without timings, the duration spreads the words; the reveal ends by the duration.
  const spread = replay([
    msg(0, state('speaking')),
    msg(10, card('alpha beta gamma delta epsilon zeta eta theta', { duration_ms: 800 })),
    { t: 400, op: 'query' }, { t: 830, op: 'query' },
  ]);
  assert.ok(words(spread[2].card.body) > 1 && words(spread[2].card.body) < 8, `half way shows part: ${spread[2].card.body}`);
  assert.equal(words(spread[3].card.body), 8, 'all words by the end of the duration');

  // A Markdown table becomes aligned columns and rows; the text above it stays as the body.
  const table = replay([msg(0, card('Your week:\n\n| Day | Plan |\n| --- | --- |\n| Mon | Gym |\n| Tue | Rest |')), { t: 2000, op: 'query' }]);
  assert.deepEqual(table[1].card.columns, ['Day', 'Plan']);
  assert.deepEqual(table[1].card.rows, [['Mon', 'Gym'], ['Tue', 'Rest']]);
  assert.match(table[1].card.body, /Your week:/);
  assert.doesNotMatch(table[1].card.body, /\|/, 'no raw table pipes in the body');

  // An empty reply opens no card.
  const empty = replay([msg(0, card('')), msg(10, card('   \n  '))]);
  assert.equal(empty[0].card.active, false);
  assert.equal(empty[1].card.active, false);

  // The X closes the card and stops speech; Escape and an outside click close a finished card.
  const closeX = replay([msg(0, state('speaking')), msg(10, card('Speaking now.')), { t: 100, op: 'close' }]);
  assert.equal(closeX[2].card.active, false);
  assert.ok(closeX[2].posts.includes('stop') && closeX[2].posts.includes('card_dismiss'), `X posts ${closeX[2].posts}`);
  const escape = replay([msg(0, card('Done talking.')), { t: 1000, op: 'key', key: 'cancel' }]);
  assert.equal(escape[1].card.active, false, 'Escape closes the card');
  const outside = replay([msg(0, card('Done talking.')), { t: 100, op: 'outside' }, { t: 1000, op: 'outside' }]);
  assert.equal(outside[1].card.active, true, 'an outside click waits until the reply is finished');
  assert.equal(outside[2].card.active, false, 'then an outside click closes it');

  // Hover pauses the collapse timers: 6 s after a silent card, 4 s after speech, 2 s after hover.
  const silent = replay([msg(0, card('Short note.')), { t: 6300, op: 'query' }, { t: 6500, op: 'query' }]);
  assert.equal(silent[1].card.active, true, 'a silent card stays about 6 s');
  assert.equal(silent[2].card.active, false, 'then collapses');
  const spoken = replay([
    msg(0, state('speaking')), msg(10, card('Spoken reply.')), msg(500, state('idle')),
    { t: 3900, op: 'query' }, { t: 4100, op: 'query' },
  ]);
  assert.equal(spoken[3].card.active, true, 'a spoken card stays about 4 s after speech');
  assert.equal(spoken[4].card.visible, true, 'it fades out');
  assert.equal(spoken[4].card.active, false, 'after the collapse time');
  const hovered = replay([
    msg(0, state('speaking')), msg(10, card('Hover me.')), { t: 100, op: 'card_hover', on: true }, msg(500, state('idle')),
    { t: 20000, op: 'query' }, { t: 20010, op: 'card_hover', on: false }, { t: 21900, op: 'query' }, { t: 22100, op: 'query' },
  ]);
  assert.equal(hovered[4].card.active, true, 'hover keeps the card open');
  assert.equal(hovered[6].card.active, true, 'about 2 s after the hover ends');
  assert.equal(hovered[7].card.active, false, 'it collapses');
});

test('long cards wrap to the card width and scroll inside the screen', () => {
  const long = Array.from({ length: 80 }, (_, i) => `Line ${i + 1} of a long reply.`).join('\n');
  const wide = 'word '.repeat(200).trim();
  const out = render([
    { t: 0, msgs: [card('Short.')] },
    { t: 3000 },
    { t: 3100, msgs: [card(wide)] },
    { t: 9000 },
    { t: 9100, msgs: [card(long)], max_h: 300 },
    { t: 15000, max_h: 300 },
    { t: 15100, max_h: 300, scroll: -100000 },
    { t: 15200, max_h: 1300 },
  ]);
  const short = out[1].layout;
  const wrapped = out[3];
  assert.equal(wrapped.render.width, out[1].render.width, 'long text keeps the card width');
  assert.ok(wrapped.layout.content_h > short.content_h * 3, 'a long line wraps onto many lines');
  const small = out[5].layout;
  assert.ok(small.card_h <= 300, `the card fits a small screen: ${small.card_h}`);
  assert.ok(small.content_h > small.card_h, 'the rest of the text is reachable by scrolling');
  assert.equal(out[6].layout.scroll, small.content_h - small.card_h, 'scrolling reaches the last line');
  assert.ok(out[7].layout.card_h <= 1300, 'the card fits a large screen too');
  for (const r of out) assert.equal(r.render.non_gray, 0);
});
