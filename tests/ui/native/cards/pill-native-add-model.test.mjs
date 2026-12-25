// The Models page's download ring and the "Add model" page, drawn by the scene keys `models: "ring"` and `add`.
// Written with the build and run once at the end of the queue, with the user's yes.
import test from 'node:test';
import assert from 'node:assert/strict';
import { render } from '../pill-probe.mjs';

const START = { t: 0, msgs: [{ type: 'reply_card', text: 'Two items.', query: 'What is on my list?' }], footer: true };
const BASE = { t: 400, footer: true, theme: 'dark', model: 'instant', list: 'menu' };

test('the ring state of the Models page draws five tappable rows', { timeout: 60_000 }, () => {
  const [, out] = render([START, { ...BASE, models: 'ring' }]);
  assert.equal(out.layout.bar.list, 'Menu');
  assert.equal(out.layout.bar.rows, 5, 'four models and the Add model row');
});

test('the add scene draws the Add model page with the four ways to add and one row for each model that can be added', { timeout: 60_000 }, () => {
  const [, out] = render([START, { ...BASE, add: true }]);
  assert.equal(out.layout.bar.list, 'Menu');
  assert.equal(out.layout.bar.rows, 6, 'the four ways and two models to add');
});
