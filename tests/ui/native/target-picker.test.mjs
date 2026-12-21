// The inline target picker on a live debug pill: a checklist in the card, one "Use N" button that
// sends every checked id in one footer_targets line, and no chevron row under it.
import test from 'node:test';
import assert from 'node:assert/strict';
import { debug, place, snapshot, withDebugPill } from './pill-probe.mjs';
import { press, report, showCard, texts, wire } from './rule-card-probe.mjs';

const items = ['Arc', 'Books', 'Bear', 'Slack', 'Spotify', 'Steam'].map((name, i) => ({ id: `app.${name.toLowerCase()}`, name, tag: i < 2 ? 'Running' : '' }));
const footer = { node: 'pick_app', options: items.map((it) => ({ id: it.id, label: it.name, mode: 'select' })) };

test('use_n_apps_sends_every_checked_id_in_one_line', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    let r = await showCard(pill, 'Which apps?', { target_picker: { kind: 'apps', items, chosen: [] }, footer });
    assert.equal(r.view.kind, 'picker');
    assert.ok(texts(r).includes('Search 6 apps...'), `placeholder: ${texts(r)}`);
    assert.ok(texts(r).includes('Running'), 'a faint Running tag');
    assert.deepEqual((await snapshot(pill)).footer.texts, [], 'the chevron row is hidden while the picker is live');

    // At 0 chosen the primary button is dimmed and sends nothing.
    assert.ok(texts(r).includes('Use 0 Apps'));
    r = await press(pill, r, 'Bar(0)');
    assert.equal(wire(pill, 'footer_targets').length, 0, 'nothing is sent at 0');

    // Check two rows; the bar names them and one line carries both ids.
    r = await press(pill, r, 'Pick(0)');
    r = await press(pill, r, 'Pick(3)');
    assert.ok(texts(r).includes('Use 2 Apps'), `bar: ${texts(r)}`);
    assert.ok(texts(r).some((t) => t.includes('Arc') && t.includes('Slack')), 'the chosen names join with commas');
    await press(pill, r, 'Bar(0)');
    const lines = wire(pill, 'footer_targets');
    assert.equal(lines.length, 1, 'one line');
    assert.deepEqual(lines[0].ids, ['app.arc', 'app.slack']);
    assert.equal(lines[0].node, 'pick_app');
    console.log('use_n_apps_sends_every_checked_id_in_one_line');
  });
});

test('a_typed_name_with_no_match_becomes_a_checked_custom_target', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    let r = await showCard(pill, 'Which apps?', { target_picker: { kind: 'apps', items, chosen: [] }, footer });
    r = await press(pill, r, 'Search');
    await debug(pill, { debug: 'footer_text', text: 'Figma' });
    await debug(pill, { debug: 'footer_key', code: 36 });
    r = await report(pill);
    assert.ok(texts(r).includes('Use 1 Apps'), `bar: ${texts(r)}`);
    assert.equal(wire(pill, 'footer_targets').length, 0, 'Return sends no turn');
    console.log('a_typed_name_with_no_match_becomes_a_checked_custom_target');
  });
});

test('a_typed_site_domain_is_offered_beside_a_matching_suggestion', { timeout: 120_000 }, async () => {
  const sites = [{ id: 'open.spotify.com', name: 'open.spotify.com', tag: '' }];
  const siteFooter = { node: 'pick_site', options: sites.map((it) => ({ id: it.id, label: it.name, mode: 'select' })) };
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    let r = await showCard(pill, 'Which websites should I use?', { target_picker: { kind: 'sites', items: sites, chosen: [] }, footer: siteFooter });
    r = await press(pill, r, 'Search');
    await debug(pill, { debug: 'footer_text', text: 'spotify.com' });
    r = await report(pill);
    assert.ok(texts(r).includes('Block spotify.com'), `typed row: ${texts(r)}`);
    assert.ok([...r.hits, ...(r.list?.rows || [])].some((h) => h.hit === 'Pick(0)'), 'the matching suggestion stays listed');
    r = await press(pill, r, 'Custom');
    assert.ok(texts(r).includes('Use 1 Websites'), `bar: ${texts(r)}`);
    r = await press(pill, r, 'Bar(0)');
    const lines = wire(pill, 'footer_targets');
    assert.equal(lines.length, 1, 'one line');
    assert.deepEqual(lines[0].ids, ['spotify.com']);
    assert.equal(lines[0].node, 'pick_site');
    console.log('a_typed_site_domain_is_offered_beside_a_matching_suggestion');
  });
});
