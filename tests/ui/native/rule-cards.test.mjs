// The Wave 1.5 rule cards on a live debug pill: the viewer's rows, a rule's own card with its
// switch, Edit and Delete, the inline search that shares the one composer field, and the chips.
import test from 'node:test';
import assert from 'node:assert/strict';
import { centroid, debug, inside, place, sleep, snapshot, state, waitFor, withDebugPill } from './pill-probe.mjs';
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
const picks = (pill) => wire(pill, 'footer_pick').map((l) => `${l.node} ${l.id}`);
/** The bold name at the top of a rule's own card, and the fill of the first switch drawn. */
const title = (r) => r.pieces.find((p) => p.strong)?.text;
const track = (r) => r.pieces.find((p) => p.kind === 'box' && p.name === 'toggle-track')?.fill;
/** The card of one rule, as the voice answers a pick of its row. */
const ruleCard = (row, extra = {}) => ({ rule_form: { rule_id: row.id, editing: false, fields: [], view: { ...row, seal: 'N/A', pass: 'N/A' } }, settle: { icon: 'list', text: `Showed ${row.name}.` }, ...extra });
const listed = { settle: { icon: 'list', text: 'Showed 3 rules.' } };

test('viewer_toggle_updates_in_place_and_buttons_send_actions', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    let r = await showCard(pill, 'You have three rules.', table(false, listed));
    assert.equal(r.view.kind, 'viewer');

    // Three rules need no search box, and every row is a way into its rule.
    assert.equal(hitRect(r, 'Search'), undefined, 'no search box under seven rules');
    for (const row of ['Row(0)', 'Row(1)', 'Row(2)']) assert.ok(hitRect(r, row), `${row} is a hit`);

    // A row is a message: it sends show:rule-002 and the list waits for the answer.
    r = await press(pill, r, 'Row(1)');
    assert.deepEqual(picks(pill), ['rules_table show:rule-002']);
    assert.ok(hitRect(r, 'Row(0)') && title(r) === undefined, 'the list stays until the reply comes');

    // The answer is the rule's own card: the list folds to its line and the card comes under it.
    const sent = Date.now();
    pill.send(state('thinking', { query: 'show rule 002' }));
    pill.send({ type: 'reply_card', text: 'Here is Video.', query: 'show rule 002', duration_ms: 200, ...ruleCard(rows(false)[1]) });
    await waitFor(async () => title(await report(pill)) === 'Video', 5000, 10);
    console.log(`rule card drawn ${Date.now() - sent} ms after the reply`);
    pill.send(state('idle'));
    await sleep(900);
    r = await report(pill);
    assert.equal(title(r), 'Video', `card title: ${texts(r)}`);
    for (const label of ['Target', 'Schedule', 'Penalty', 'Seal', 'Pass', 'Edit', 'Delete']) assert.ok(texts(r).includes(label), `${label} row`);
    assert.ok(texts(r).includes('Weekdays, 9:00 AM to 5:00 PM'), 'a long value shows whole');
    assert.ok(!texts(r).includes('Here is Video.'), 'the sentence is spoken, not drawn');
    assert.equal(hitRect(r, 'Row(0)'), undefined, 'the list is not on this card');
    let drawn = (await debug(pill, { debug: 'bubbles' })).bubbles;
    assert.deepEqual(drawn.filter((d) => d.icon === 'list').map((d) => [d.card, d.text]), [[false, 'Showed 3 rules.']], 'the list folded to one line');
    assert.equal(drawn.at(-1).card, true, 'the rule is a card of its own');
    const turns = (await snapshot(pill)).turns;
    const off = track(r);

    // The switch sends toggle:rule-002 and the in_place reply flips it on the same card, no new turn.
    r = await press(pill, r, 'Toggle(0)');
    assert.equal(picks(pill).at(-1), 'rule_card toggle:rule-002');
    pill.send({ type: 'reply_card', text: 'Video is on.', query: 'Turn Video on.', duration_ms: 200, ...ruleCard(rows(true)[1], { in_place: true }) });
    await sleep(700);
    r = await report(pill);
    assert.equal(title(r), 'Video', 'the same card');
    assert.notEqual(track(r), off, 'the switch now shows on');
    assert.equal((await snapshot(pill)).turns, turns, 'no new turn');

    // Edit, Delete and the top strip are messages too.
    r = await press(pill, r, 'Pencil(0)');
    r = await press(pill, r, 'Trash(0)');
    r = await press(pill, r, 'Chevron(0)');
    assert.deepEqual(picks(pill).slice(2), ['rule_card edit:rule-002', 'rule_card delete:rule-002', 'rule_card list']);

    // The list comes back as a new card and the rule's card folds to its line; a sealed rule's
    // card dims its Delete.
    r = await showCard(pill, 'You have three rules.', table(true, listed), 'show rules');
    assert.ok(hitRect(r, 'Row(2)'), 'the list is back');
    drawn = (await debug(pill, { debug: 'bubbles' })).bubbles;
    assert.ok(drawn.some((d) => !d.card && d.text === 'Showed Video.'), `the rule's card folded: ${JSON.stringify(drawn)}`);
    r = await press(pill, r, 'Row(2)');
    assert.equal(picks(pill).at(-1), 'rules_table show:rule-003');
    r = await showCard(pill, 'Here is Night.', ruleCard(rows(true)[2]), 'show rule 003');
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

test('delete_several_and_seal_cards_hold_their_two_answers_and_leave_no_button_row', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const yesNo = (node) => ({ node, options: [{ id: 'yes', label: 'Yes', mode: 'select' }, { id: 'no', label: 'No', mode: 'select' }] });
    const named = (r, word) => r.pieces.filter((p) => p.kind === 'text' && p.text === word).at(-1);
    const frame = (r) => r.pieces.find((p) => p.kind === 'box' && p.name === 'delete-box')?.rect;
    /** How many drawn pixels of the word are in colour: the report gives gray only, so red is read off the picture. */
    const tinted = (shot, r, word) => centroid(shot, named(r, word).rect, (px) => Math.abs(px[0] - px[2]) > 60).n;
    /** The box is drawn, both buttons sit under it, side by side, and all of it is on the card. */
    const laidOut = (r, what) => {
      const [box, no, yes] = [frame(r), hitRect(r, 'Bar(0)'), hitRect(r, 'Bar(1)')];
      assert.ok(box && no && yes, `${what}: the box and both buttons are drawn: ${texts(r)}`);
      for (const b of [no, yes]) assert.ok(b[1] >= box[1] + box[3] - 0.5 && inside(b, r.viewport), `${what}: a button under the box, on the card`);
      assert.ok(inside(box, r.viewport), `${what}: the box is on the card`);
      assert.ok(no[0] + no[2] <= yes[0] || yes[0] + yes[2] <= no[0], `${what}: the buttons do not overlap`);
      return box;
    };

    // Deleting six rules: four lines, a count of the rest, Cancel and a red Delete.
    const gone = ['Music', 'Games', 'Shopping', 'Chat'].map((name) => ({ name, target: `${name.toLowerCase()}.example`, schedule: 'Always On' }));
    let r = await showCard(pill, 'Delete every rule without a seal?', { delete_confirm: { node: 'confirm_delete_all', rules: gone, more: 2 }, settle: { icon: 'trash', text: 'Asked to confirm deleting 6 rules.' }, footer: yesNo('confirm_delete_all') }, 'Delete all rules');
    assert.equal(r.view.kind, 'delete');
    let box = laidOut(r, 'delete');
    for (const word of ['Music', 'music.example · Always On', 'Chat', 'and 2 more']) assert.ok(named(r, word) && inside(named(r, word).rect, box), `${word} is inside the box: ${texts(r)}`);
    assert.ok(named(r, 'and 2 more').rect[1] > named(r, 'Chat').rect[1], 'the count comes under the last rule');
    let shot = await snapshot(pill);
    assert.ok(tinted(shot, r, 'Delete') > 0 && tinted(shot, r, 'Cancel') === 0, `Delete is red, Cancel is not (${tinted(shot, r, 'Delete')} and ${tinted(shot, r, 'Cancel')} red pixels)`);
    assert.deepEqual(shot.footer.texts, [], 'no Yes and No row under the delete card');
    await press(pill, r, 'Bar(0)');
    await press(pill, r, 'Bar(1)');
    assert.deepEqual(picks(pill), ['confirm_delete_all no', 'confirm_delete_all yes']);

    // Sealing one rule: the rule, its target and the seal, with a plain Seal button.
    r = await showCard(pill, 'Seal News?', { seal_confirm: { node: 'confirm_seal_countdown', name: 'News', target: 'news.example', seal: '10 minute countdown' }, settle: { icon: 'lock', text: 'Asked to confirm sealing News.' }, footer: yesNo('confirm_seal_countdown') }, 'Seal the News rule');
    assert.equal(r.view.kind, 'delete');
    box = laidOut(r, 'seal');
    for (const word of ['News', 'news.example', '10 minute countdown']) assert.ok(named(r, word) && inside(named(r, word).rect, box), `${word} is inside the box: ${texts(r)}`);
    assert.ok(!texts(r).includes('Delete') && !texts(r).includes('Schedule'), `a seal card deletes nothing: ${texts(r)}`);
    shot = await snapshot(pill);
    assert.equal(tinted(shot, r, 'Seal') + tinted(shot, r, 'Cancel'), 0, 'Seal is a plain button, not a red one');
    assert.deepEqual(shot.footer.texts, [], 'no Yes and No row under the seal card');
    await press(pill, r, 'Bar(0)');
    await press(pill, r, 'Bar(1)');
    assert.deepEqual(picks(pill).slice(2), ['confirm_seal_countdown no', 'confirm_seal_countdown yes']);
    console.log('delete_several_and_seal_cards_hold_their_two_answers_and_leave_no_button_row');
  });
});
