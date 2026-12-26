// The Wave 1.5 rule cards on a live debug pill: the viewer's rows, a rule's page with its switch,
// Edit and Delete, the inline search that shares the one composer field, and the composer chips.
import test from 'node:test';
import assert from 'node:assert/strict';
import { debug, place, sleep, snapshot, withDebugPill } from './pill-probe.mjs';
import { hitRect, press, report, showCard, texts, wire } from './rule-card-probe.mjs';

const rows = (videoOn) => [
  { id: 'rule-001', name: 'News', target: 'news.com', schedule: 'Always On', penalty: 'Force Close', enabled: true, sealed: false },
  { id: 'rule-002', name: 'Video', target: 'youtube.com', schedule: 'Weekdays, 9:00 AM to 5:00 PM', penalty: 'Minimize', enabled: videoOn, sealed: false },
  { id: 'rule-003', name: 'Night', target: 'Whole Device', schedule: 'Always On', penalty: 'Force Close', enabled: true, sealed: true },
];
const table = (videoOn, extra = {}) => ({ rules_table: { rows: rows(videoOn) }, ...extra });
// Seven rules: the number from which the list gets its search box.
const more = ['Music', 'Games', 'Shopping', 'Chat'].map((name, i) => ({ id: `rule-01${i}`, name, target: `${name.toLowerCase()}.example`, schedule: 'Always On', penalty: 'Force Close', enabled: true, sealed: false }));
const long = { rules_table: { rows: [...rows(true), ...more] } };
const picks = (pill) => wire(pill, 'footer_pick').map((l) => l.id);
/** The bold name at the top of a rule's page, and the fill of the first switch drawn. */
const title = (r) => r.pieces.find((p) => p.strong)?.text;
const track = (r) => r.pieces.find((p) => p.kind === 'box' && p.name === 'toggle-track')?.fill;

test('viewer_toggle_updates_in_place_and_buttons_send_actions', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    let r = await showCard(pill, 'You have three rules.', table(false));
    assert.equal(r.view.kind, 'viewer');
    const turns = (await snapshot(pill)).turns;

    // Three rules need no search box, and every row is a way into its rule.
    assert.equal(hitRect(r, 'Search'), undefined, 'no search box under seven rules');
    for (const row of ['Row(0)', 'Row(1)', 'Row(2)']) assert.ok(hitRect(r, row), `${row} is a hit`);

    // A row opens its rule's page: the bold name, what is set, then Edit and Delete.
    r = await press(pill, r, 'Row(1)');
    await sleep(300);
    r = await report(pill);
    assert.equal(title(r), 'Video', `page title: ${texts(r)}`);
    for (const label of ['Target', 'Schedule', 'Penalty', 'Edit', 'Delete']) assert.ok(texts(r).includes(label), `${label} row`);
    for (const label of ['Seal', 'Pass']) assert.ok(!texts(r).includes(label), `no ${label} row when none is set`);
    assert.ok(texts(r).includes('Weekdays, 9:00 AM to 5:00 PM'), 'a long value shows whole');
    assert.equal(hitRect(r, 'Row(0)'), undefined, 'the list has left the card');
    const off = track(r);

    // The switch sends toggle:rule-002 and the in_place reply flips it on the open page, no new turn.
    r = await press(pill, r, 'Toggle(1)');
    assert.deepEqual(picks(pill), ['toggle:rule-002']);
    pill.send({ type: 'reply_card', text: 'Video is on.', query: 'Turn Video on.', duration_ms: 200, ...table(true, { in_place: true }) });
    await sleep(700);
    r = await report(pill);
    assert.equal(title(r), 'Video', 'the page stays open');
    assert.notEqual(track(r), off, 'the switch now shows on');
    assert.equal((await snapshot(pill)).turns, turns, 'no new turn');

    // Edit and Delete send edit: and delete:.
    r = await press(pill, r, 'Pencil(1)');
    r = await press(pill, r, 'Trash(1)');
    assert.deepEqual(picks(pill), ['toggle:rule-002', 'edit:rule-002', 'delete:rule-002']);

    // The top strip goes back to the list; a sealed rule's page dims its Delete.
    r = await press(pill, r, 'Chevron(1)');
    await sleep(300);
    r = await report(pill);
    assert.ok(hitRect(r, 'Row(2)'), 'the list is back');
    r = await press(pill, r, 'Row(2)');
    await sleep(300);
    r = await report(pill);
    assert.equal(title(r), 'Night');
    const trash = r.pieces.filter((p) => p.kind === 'icon' && p.icon === 'Trash');
    assert.ok(trash.length && Math.abs(trash.at(-1).opacity - 0.45) < 0.01, 'Delete at 0.45 when sealed');
    console.log('viewer_toggle_updates_in_place_and_buttons_send_actions');
  });
});

test('inline_search_filters_without_sending_a_turn', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    let r = await showCard(pill, 'You have 7 rules.', long);
    const before = { turns: (await snapshot(pill)).turns, actions: wire(pill, 'footer_pick').length };
    assert.ok(hitRect(r, 'Search'), 'the search box is a hit from seven rules');
    assert.ok(texts(r).includes('Search rules'), `placeholder: ${texts(r)}`);
    r = await press(pill, r, 'Search');
    assert.equal(r.view.searching, true, 'a click enters search mode');
    assert.equal((await snapshot(pill)).typing_field, true, 'the one composer field takes the typing');

    // Typed text filters on every key and shows only in the inline box.
    await debug(pill, { debug: 'footer_text', text: 'vid' });
    r = await report(pill);
    assert.equal(r.view.query, 'vid');
    assert.deepEqual(r.list.rows.filter((h) => h.hit.startsWith('Row(')).length, 1, 'one row matches');
    assert.ok(texts(r).includes('vid'), 'the inline box shows the typed text');

    // Return sends no turn.
    await debug(pill, { debug: 'footer_key', code: 36 });
    r = await report(pill);
    assert.equal(wire(pill, 'footer_pick').length, before.actions);
    assert.equal(wire(pill, 'footer_submit').length, 0, 'Return sent nothing');
    assert.equal((await snapshot(pill)).turns, before.turns);

    // Esc clears the text first, then leaves search mode.
    await debug(pill, { debug: 'footer_key', code: 53 });
    r = await report(pill);
    assert.deepEqual([r.view.query, r.view.searching], ['', true]);
    await debug(pill, { debug: 'footer_key', code: 53 });
    r = await report(pill);
    assert.equal(r.view.searching, false);

    // No match shows the empty state.
    r = await press(pill, r, 'Search');
    await debug(pill, { debug: 'footer_text', text: 'zzz' });
    r = await report(pill);
    assert.ok(texts(r).includes('No rules match'));
    console.log('inline_search_filters_without_sending_a_turn');
  });
});

test('every_card_action_has_a_chip_and_primary_chips_are_filled', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const footer = { node: 'review_rule', options: [
      { id: 'cancel_rule', label: 'Cancel', mode: 'select' },
      { id: 'save_rule', label: 'Save Rule', mode: 'select', primary: true },
    ] };
    await showCard(pill, 'Ready to save?', { rule_form: { stage: 'review', done: [{ field: 'name', label: 'Name', value: 'Focus' }] }, footer });
    const shot = await snapshot(pill);
    assert.deepEqual(shot.footer.texts, [], 'the card has its own Cancel and Save Rule, so no bottom chip repeats them');
    console.log('every_card_action_has_a_chip_and_primary_chips_are_filled');
  });
});
