// The terms menu on a live debug pill: six options show as one chip between two chevrons, a click
// on the right chevron moves the counter, and the chip picks the option it shows. The layout rules
// themselves are the pill's Rust tests (app_discovery::chevron_row).
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { ROOT, click, place, sleep, snapshot, waitFor, withDebugPill } from '../pill-probe.mjs';

const NODE = 'ask_term';
const MAEVE = readFileSync(join(ROOT, 'voice_rs/dialogue/maeve.toml'), 'utf8');
/** The real options of the terms question, in order. */
const TERMS = [...MAEVE.split(`[node.${NODE}]`)[1].split('\n[node.')[0].matchAll(/^id = "([^"]+)"\nlabel = "([^"]+)"\nmode = "([^"]+)"/gm)].map(([, id, label, mode]) => ({ id, label, mode }));
const rawLines = (pill, action) => pill.output().split('\n').filter((l) => l.includes(`"action":"${action}"`));
/** A global point on the footer, `x` points from the card's left edge. */
const cell = (s, x) => ({ x: s.card[0] + x, y: s.card[1] + s.footer.top + 15 });

test('the terms menu shows chevrons and next moves to target', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    assert.equal(TERMS.length, 6, 'the terms question has six options');
    pill.send({ type: 'state', state: 'thinking', query: 'What terms can you explain?' });
    pill.send({ type: 'reply_card', text: 'I can explain rule, target, schedule, penalty, pass and seal. Which one?', query: 'What terms can you explain?', duration_ms: 200, footer: { node: NODE, options: TERMS } });
    await sleep(900);
    const first = await snapshot(pill);
    assert.deepEqual(first.footer.texts, ['Rule 1/6', '‹', '›'], 'the chip with its counter between the two chevrons');

    // The right chevron moves to the next term. Cells are placed from the real card width.
    await click(pill, cell(first, first.card[2] - 30));
    assert.ok(await waitFor(async () => (await snapshot(pill)).footer.texts[0] === 'Target 2/6', 3000), 'the chip now reads Target 2/6');
    const second = await snapshot(pill);
    assert.deepEqual(second.footer.texts, ['Target 2/6', '‹', '›']);

    // The chip picks the option it shows.
    await click(pill, cell(second, second.card[2] / 2));
    await waitFor(() => rawLines(pill, 'footer_pick').length > 0, 3000);
    assert.deepEqual(rawLines(pill, 'footer_pick'), ['{"action":"footer_pick","node":"ask_term","id":"target"}'], 'one footer_pick for target');
    console.log('the terms menu shows chevrons and next moves to target: ok');
  });
});
