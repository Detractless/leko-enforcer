// The inline Rules Table under a reply bubble: five columns, a monospaced right-aligned STATE, row
// hover detail and four gated composer chips. Runs against a live debug pill on screen.
import test from 'node:test';
import assert from 'node:assert/strict';
import { debug, mid, place, sleep, snapshot, state, withDebugPill } from './pill-probe.mjs';

const ALL = ['edit', 'rename', 'toggle', 'delete'];
const ROWS = [
  { id: 'rule-001', name: 'YouTube', target: 'Specific Websites: youtube.com', schedule: 'Always On', modifier: 'Lock Screen', enabled: true, sealed: false, actions: ALL },
  { id: 'rule-002', name: 'Games', target: 'Specific Apps: Steam', schedule: 'Routine: days 1 2 3, 09:00 to 17:00', modifier: 'None', enabled: false, sealed: false, actions: ALL },
  { id: 'rule-003', name: 'Night', target: 'Whole Device: Lock Screen', schedule: 'Always On', modifier: 'None', enabled: true, sealed: true, actions: ['edit', 'rename'] },
];

async function showTable(pill, rows = ROWS) {
  const query = 'What rules do I have?';
  pill.send(state('thinking', { query }));
  pill.send({ type: 'reply_card', text: 'You have three rules.', query, duration_ms: 200, rules_table: { rows } });
  pill.send(state('speaking', { duration_ms: 200 }));
  await sleep(900);
  pill.send(state('idle'));
  await sleep(600);
  return (await debug(pill, { debug: 'rules' })).rules;
}

const rowPiece = (r, i) => r.pieces.find((p) => p.kind === 'row' && p.index === i);

test('the_table_matches_native_typography_and_columns', async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const r = await showTable(pill);
    const head = r.pieces.find((p) => p.kind === 'table_head');
    assert.equal(r.view.kind, 'table');
    assert.deepEqual(head.cells, ['RULE', 'TARGET', 'SCHEDULE', 'MODIFIER', 'STATE']);
    assert.equal(head.rect[2], 540, 'the table is 540 wide');
    assert.equal(head.pt, 10.5);
    assert.equal(head.weight, 0.4);
    assert.equal(head.state_right, true);
    const first = rowPiece(r, 0);
    assert.deepEqual(first.cells, ['#001 YouTube', 'Specific Websites: youtube.com', 'Always On', 'Lock Screen', 'On']);
    assert.deepEqual([rowPiece(r, 1).state, rowPiece(r, 2).state], ['Off', 'Sealed']);
    assert.equal(first.pt, 11.5);
    assert.equal(first.state_mono, true, 'STATE is monospaced');
    assert.equal(first.state_right, true, 'STATE is right aligned');
    assert.equal(first.rect[3] > 0 && first.divider[1] > 0, true, 'a 1 px p.border divider sits under the row');
    const rows = [0, 1, 2].map((i) => rowPiece(r, i).rect);
    assert.ok(rows[1][1] > rows[0][1] && rows[2][1] > rows[1][1], 'rows run top to bottom');
    console.log('the_table_matches_native_typography_and_columns');
  });
});

test('row_click_highlights_and_loads_gated_chips', async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const r = await showTable(pill);
    const at = mid(rowPiece(r, 0).rect);
    await debug(pill, { debug: 'mouse', kind: 'moved', x: at.x, y: at.y });
    await sleep(500);
    const hover = (await debug(pill, { debug: 'rules' })).rules;
    assert.ok(hover.tooltip, 'hover shows the shared tooltip');
    assert.notEqual(hover.note, null, 'the tooltip carries the full rule detail');
    await debug(pill, { debug: 'mouse', kind: 'down', x: at.x, y: at.y });
    await debug(pill, { debug: 'mouse', kind: 'up', x: at.x, y: at.y });
    await sleep(600);
    const after = (await debug(pill, { debug: 'rules' })).rules;
    assert.equal(after.view.selected, 0);
    assert.equal(rowPiece(after, 0).selected, true, 'the clicked row is highlighted');
    const open = (await snapshot(pill)).footer;
    assert.deepEqual(open.texts.slice(0, 4).map((t) => t.replace(/ \d\/\d$/, '')), ['Edit', 'Rename…', 'Turn Off', 'Delete'], 'four chips load');
    assert.equal(open.height, 130, 'the live composer footer keeps its 130 px');

    const sealed = mid(rowPiece(after, 2).rect);
    await debug(pill, { debug: 'mouse', kind: 'down', x: sealed.x, y: sealed.y });
    await debug(pill, { debug: 'mouse', kind: 'up', x: sealed.x, y: sealed.y });
    await sleep(600);
    const gated = (await snapshot(pill)).footer;
    const shown = gated.texts.join(' ');
    assert.match(shown, /Edit/);
    assert.doesNotMatch(shown, /Turn (On|Off)|Delete/, 'a denied action is not a chip at all');
    console.log('row_click_highlights_and_loads_gated_chips');
  });
});
