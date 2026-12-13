// The inline Rule Form under a reply bubble: a 540 px grid of six read-only fields. Runs against a
// live debug pill on screen. Geometry and colour math are in the pill's Rust tests (inline_rules).
import test from 'node:test';
import assert from 'node:assert/strict';
import { debug, mid, outputLines, place, sleep, snapshot, state, withDebugPill } from './pill-probe.mjs';

const GRID = ['name', 'target', 'schedule', 'penalty', 'seal', 'pass'];
const FIELDS = [
  { field: 'name', label: 'Rule Name', value: 'YouTube' },
  { field: 'target', label: 'Target', value: 'Specific Websites: youtube.com' },
  { field: 'schedule', label: 'Schedule', value: '' },
  { field: 'penalty', label: 'Penalty', value: 'Lock Screen' },
  { field: 'pass', label: 'Pass', value: '', chosen: false },
  { field: 'seal', label: 'Seal', value: 'No Seal' },
];
const DARK = { ink: 0xf2, muted: 0x8e, border: 0x44, box: 0x15 };
const LIGHT = { ink: 0x14, muted: 0x6e, border: 0xb0, box: 0xfa };

async function showForm(pill, form = { fields: FIELDS }) {
  const query = 'Make a rule';
  pill.send(state('thinking', { query }));
  pill.send({ type: 'reply_card', text: 'Here is the rule so far.', query, duration_ms: 200, rule_form: form });
  pill.send(state('speaking', { duration_ms: 200 }));
  await sleep(900);
  pill.send(state('idle'));
  await sleep(600);
  return (await debug(pill, { debug: 'rules' })).rules;
}

const piece = (r, kind, field) => r.pieces.find((p) => p.kind === kind && (!field || p.field === field));
const palette = (r) => (piece(r, 'field', 'name').box_fill[0] === DARK.box ? DARK : LIGHT);

test('the_form_has_no_header_and_starts_at_the_grid', async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const r = await showForm(pill);
    const form = piece(r, 'form');
    assert.equal(r.view.kind, 'form');
    assert.equal(form.rect[2], 540, 'the view is 540 wide');
    assert.equal(form.radius, 12);
    assert.equal(form.fill[1] > 0 && form.stroke[1] > 0, true, 'bot_bubble fill and bot_border stroke are drawn');
    const first = piece(r, 'field', 'name');
    assert.equal(first.rect[0] - form.rect[0], 14, 'left padding is 14');
    assert.equal(first.rect[1] - form.rect[1], 12 + 14 + 4, 'the grid starts 12 under the top: padding, then a label line');
    assert.equal(r.pieces.some((p) => /new rule|edit rule|#005/i.test(JSON.stringify(p))), false, 'no header and no tag');
    assert.ok(form.rect[1] >= r.viewport[1], 'the form sits inside the card view');
    const gone = await showForm(pill, { fields: [] });
    assert.equal(gone.view.kind, 'none', 'a payload with no fields clears the view');
    console.log('the_form_has_no_header_and_starts_at_the_grid');
  });
});

test('the_grid_has_two_columns_and_three_rows_in_order', async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const r = await showForm(pill);
    const boxes = GRID.map((k) => piece(r, 'field', k));
    assert.deepEqual(boxes.map((b) => b.label), ['Rule Name', 'Target', 'Schedule', 'Penalty', 'Seal', 'Pass']);
    for (let row = 0; row < 3; row += 1) {
      const [a, b] = [boxes[row * 2], boxes[row * 2 + 1]];
      assert.equal(a.rect[1], b.rect[1], 'two fields share a row');
      assert.equal(b.rect[0] - (a.rect[0] + a.rect[2]), 14, 'column gap is 14');
      assert.equal(a.rect[3], 30, 'boxes are 30 tall');
      if (row > 0) {
        const above = boxes[row * 2 - 2];
        assert.equal(a.rect[1] - (above.rect[1] + above.rect[3]), 10 + 14 + 4, 'row gap 10 plus the next label line');
      }
    }
    console.log('the_grid_has_two_columns_and_three_rows_in_order');
  });
});

test('unchosen_fields_show_pending_and_active_field_uses_listen_border', async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const r = await showForm(pill);
    const c = palette(r);
    const schedule = piece(r, 'field', 'schedule');
    const pass = piece(r, 'field', 'pass');
    const name = piece(r, 'field', 'name');
    for (const f of [schedule, pass]) {
      assert.equal(f.text, 'Pending');
      assert.equal(f.pending, true);
      assert.equal(f.text_ink[0], c.muted, 'Pending is muted');
      assert.ok(Math.abs(f.opacity - 0.62) < 1e-6, `Pending opacity is 0.62 (layer stores f32), got ${f.opacity}`);
    }
    assert.equal(name.pending, false);
    assert.equal(name.text_ink[0], c.ink);
    assert.equal(name.radius, 8);
    assert.equal(name.box_fill[0], c.box);
    assert.equal(r.view.active, 'schedule', 'the first Pending field in grid order is the active step');
    assert.equal(schedule.active, true);
    assert.equal(schedule.label_ink[0], c.ink, 'the active label is ink');
    assert.equal(name.label_ink[0], c.muted, 'other labels are muted');
    assert.notDeepEqual(schedule.stroke, name.stroke, 'the active box draws listen_border, not the plain border');
    assert.equal(name.stroke[0], c.border);
    console.log('unchosen_fields_show_pending_and_active_field_uses_listen_border');
  });
});

test('field_hover_shows_tooltip_and_click_jumps_field', async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const r = await showForm(pill);
    const target = piece(r, 'field', 'target');
    const at = mid(target.rect);
    await debug(pill, { debug: 'mouse', kind: 'moved', x: at.x, y: at.y });
    await sleep(500);
    const hover = (await debug(pill, { debug: 'rules' })).rules;
    assert.notEqual(hover.note, null, 'hover opens the shared tooltip with a note');
    assert.ok(hover.tooltip, 'the existing tooltip panel is showing');
    assert.match(hover.hot, /Field/, 'the hovered box is lit');
    const before = outputLines(pill).filter((l) => l.action === 'footer_pick').length;
    await debug(pill, { debug: 'mouse', kind: 'down', x: at.x, y: at.y });
    await debug(pill, { debug: 'mouse', kind: 'up', x: at.x, y: at.y });
    await sleep(400);
    const picks = outputLines(pill).filter((l) => l.action === 'footer_pick').slice(before);
    assert.deepEqual(picks.map((p) => [p.node, p.id]), [['rule_form', 'jump:target']], 'a click sends one field jump');
    const after = (await debug(pill, { debug: 'rules' })).rules;
    assert.equal(after.view.active, 'target', 'the clicked field becomes the active step in place');
    assert.equal(piece(after, 'field', 'target').active, true);
    assert.ok((await snapshot(pill)).footer.height <= 130, 'the composer footer keeps its height');
    console.log('field_hover_shows_tooltip_and_click_jumps_field');
  });
});
