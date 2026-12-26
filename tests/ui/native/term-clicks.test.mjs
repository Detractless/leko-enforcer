// Term clicks on a live debug pill: hovering tints a term and shows the hand with no popup, a click
// sends one typed "What is TERM?" turn, and a click inside a live card settles it so the answer's
// Continue chip brings the same card back.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { ROOT, click, debug, place, reply, sleep, snapshot, state, withDebugPill } from './pill-probe.mjs';
import { RICH, blank, centre, hints, move, seen } from './term-probe.mjs';
import { press, report, showCard, wire } from './rule-card-probe.mjs';

const TERMS = JSON.parse(readFileSync(join(ROOT, 'docs/vocab/leko-terms.json'), 'utf8')).terms;
const word = (id) => TERMS.find((t) => t.id === id).forms[0];
const asked = (pill) => wire(pill, 'footer_text').filter((l) => l.node === '_composer');
/** The first term in view whose pointer spot (the left part of its word) lies on one line. */
const pick = (t) => seen(t).find((m) => m.term === 'target') || seen(t)[0];

test('hovering_a_term_tints_it_and_opens_no_popup', { timeout: 120_000 }, async () => {
  for (const theme of ['dark', 'light']) {
    await withDebugPill(async (pill) => {
      await place(pill, 'bottom');
      await reply(pill, RICH, 'What can I do?', { settle: 700 });
      let t = await hints(pill);
      const m = pick(t);
      assert.ok(m, 'a term is in view');
      assert.equal((await snapshot(pill)).hand, false, 'the arrow cursor at rest');
      const rest = await snapshot(pill);
      // The tint is a rounded box (radius 4), so its corners stay clear: sample a grid across the word.
      const pts = [];
      for (let i = 0; i < 9; i += 1) for (let j = 0; j < 3; j += 1) pts.push([m.rect[0] + 2 + (m.rect[2] - 4) * i / 8, m.rect[1] + 2 + (m.rect[3] - 4) * (j + 0.5) / 3]);
      const sample = (shot) => pts.map((p) => shot.at(...p));
      const before = sample(rest);
      await move(pill, centre(m));
      t = await hints(pill);
      assert.notEqual(t.hot, null, `${theme}: the term under the pointer is hot`);
      assert.ok(t.hot_layers >= 2, `${theme}: a tint and a brighter underline are drawn (${t.hot_layers})`);
      assert.equal(t.tooltip, undefined, 'no tooltip object exists');
      const on = await snapshot(pill);
      assert.equal(on.hand, true, `${theme}: the pointing hand shows`);
      const after = sample(on);
      const deltas = after.map((a, i) => (theme === 'dark' ? 1 : -1) * (a[0] - before[i][0]));
      const strongest = Math.max(...deltas);
      assert.ok(strongest >= 3, `${theme}: the word is tinted ${theme === 'dark' ? 'brighter' : 'darker'} by at least 3 levels; strongest change ${strongest} of ${deltas.length} points; corner ${before[0]} to ${after[0]}, rect ${m.rect}`);
      assert.deepEqual([on.card, on.content_h, on.layers.bubbles], [rest.card, rest.content_h, rest.layers.bubbles], 'the bubble and card size do not change');
      await move(pill, blank(t));
      t = await hints(pill);
      assert.deepEqual([t.hot, t.hot_layers], [null, 0], `${theme}: leaving clears the tint`);
      const off = await snapshot(pill);
      assert.equal(off.hand, false, `${theme}: the arrow cursor comes back`);
      assert.deepEqual(sample(off), before,`${theme}: the pixels are back to rest`);
    }, { theme });
  }
});

test('clicking_a_term_sends_one_what_is_term_turn', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    await reply(pill, RICH, 'What can I do?', { settle: 700 });
    const t = await hints(pill);
    const m = pick(t);
    const menu = (await snapshot(pill)).menu.open;
    await click(pill, centre(m));
    await sleep(300);
    const lines = asked(pill);
    assert.equal(lines.length, 1, 'one footer_text line');
    assert.deepEqual([lines[0].action, lines[0].node, lines[0].id, lines[0].text], ['footer_text', '_composer', '_composer', `What is ${word(m.term)}?`]);
    assert.equal((await snapshot(pill)).menu.open, menu, 'the corner menu did not change');
    // A double click is still one question.
    await sleep(700);
    const next = seen(await hints(pill)).find((x) => x.term !== m.term) || m;
    await click(pill, centre(next));
    await click(pill, centre(next));
    await sleep(300);
    assert.equal(asked(pill).length, 2, 'a double click added exactly one more question');
  });
});

test('continue_chip_after_a_card_term_click_reopens_the_same_card', { timeout: 150_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const form = { rule_form: { stage: 'step', done: [{ field: 'schedule', label: 'Schedule', value: 'Pomodoro Schedule' }] } };
    const settle = { settle: { icon: 'edit', text: 'Started a rule.' } };
    let r = await showCard(pill, 'Choose a target for this rule.', { ...form, ...settle });
    const live = JSON.stringify(r.view);
    let t = await hints(pill);
    const prompt = t.marks.find((x) => x.term === 'target');
    assert.ok(prompt, 'the term in the live card prompt is underlined');
    const step = t.marks.find((x) => x.term === 'pomodoro_schedule');
    assert.ok(step, 'the term in a finished step value is underlined');
    await click(pill, centre(prompt));
    await sleep(300);
    assert.equal(asked(pill).length, 1, 'one question from the card prompt');
    assert.equal(asked(pill)[0].text, `What is ${word('target')}?`);
    // The voice answers with a normal reply and the Continue chip; the card settles into history.
    const cont = { node: 'continue', options: [{ id: 'continue_rule', label: 'Continue rule setup', mode: 'select', primary: true }] };
    pill.send(state('thinking', { query: 'What is Target?' }));
    pill.send({ type: 'reply_card', text: 'A target is what a rule watches.', query: 'What is Target?', duration_ms: 200, footer: cont });
    await sleep(900);
    pill.send(state('idle'));
    await sleep(600);
    const drawn = (await debug(pill, { debug: 'bubbles' })).bubbles;
    assert.deepEqual([drawn[0].card, drawn[0].icon, drawn[0].text], [false, 'edit', 'Started a rule.'], 'the card settled into one icon and summary bubble');
    assert.equal(drawn.at(-1).card, false, 'the answer is a normal bubble');
    assert.equal((await report(pill)).view.kind, 'none', 'no live card while the answer shows');
    const shot = await snapshot(pill);
    assert.deepEqual(shot.footer.texts, ['Continue rule setup'], 'the Continue chip is shown');
    await click(pill, { x: shot.card[0] + 40, y: shot.card[1] + shot.footer.top + 15 });
    await sleep(300);
    const chosen = wire(pill, 'footer_pick').at(-1);
    assert.equal(chosen?.id, 'continue_rule', 'the chip sends its pick');
    // The voice brings the same card back at the same step.
    pill.send(state('thinking', { query: 'Continue rule setup' }));
    pill.send({ type: 'reply_card', text: 'Choose a target for this rule.', query: 'Continue rule setup', duration_ms: 200, ...form, ...settle });
    await sleep(900);
    pill.send(state('idle'));
    await sleep(600);
    r = await report(pill);
    assert.equal(JSON.stringify(r.view), live, 'the same card at the same step is live again');
    const again = (await debug(pill, { debug: 'bubbles' })).bubbles;
    assert.equal(again.at(-1).card, true, 'the live card draws as a card');
    assert.equal(again.filter((d) => d.icon === 'edit').length, 1, 'the earlier card stays one settle bubble');
  });
});

test('a_term_in_an_inspector_value_is_clickable', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const rules = [{ id: 'rule-001', name: 'Focus', target: 'Websites: news.com', schedule: 'Pomodoro Schedule', penalty: 'Force Close', enabled: true, sealed: false }];
    let r = await showCard(pill, 'You have one rule.', { rules_table: { rows: rules } });
    // A row asks for the rule's own card; its values sit on the right, in gray.
    r = await press(pill, r, 'Row(0)');
    assert.equal(wire(pill, 'footer_pick').at(-1)?.id, 'show:rule-001');
    r = await showCard(pill, 'Here is Focus.', { rule_form: { rule_id: 'rule-001', editing: false, fields: [], view: rules[0] } }, 'show rule 001');
    assert.equal(r.view.kind, 'viewer');
    const t = await hints(pill);
    const mark = t.marks.find((x) => x.term === 'pomodoro_schedule');
    assert.ok(mark, `the value on the rule's own card is underlined: ${JSON.stringify(t.marks.map((x) => x.term))}`);
    await click(pill, centre(mark));
    await sleep(300);
    assert.deepEqual(asked(pill).map((l) => l.text), [`What is ${word('pomodoro_schedule')}?`]);
  });
});
