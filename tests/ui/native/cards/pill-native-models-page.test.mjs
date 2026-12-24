// The Models page on the real bar: it opens from the Models row, steps back with its title and Esc, a tap on a switch sends one word, and nine rows stay eight rows tall and scroll.
import test from 'node:test';
import assert from 'node:assert/strict';
import { actionCount, actionsFrom, click, corner, debug, openMenu, place, reply, sleep, snapshot, withDebugPill } from '../pill-probe.mjs';

const QUERY = 'What is on my list today?';
const SHORT = 'Two things today.';
const entry = (id, group, state) => ({ id, name: id[0].toUpperCase() + id.slice(1), group, state });
const MIXED = [entry('instant', 'device', 'ready'), entry('claude', 'tool', 'ready'), entry('gemini', 'tool', 'connect'), entry('codex', 'tool', 'ready')];
/** The keys the page takes, by key code, through the debug pill. */
const KEY = { down: 125, up: 126, enter: 36, space: 49, esc: 53 };
const press = (pill, code) => debug(pill, { debug: 'footer_key', code });

/** Opens Settings with a right-click on the bar, then the Models page with a tap on the "Models" row. */
async function openModels(pill, rest, count) {
  const settings = await openMenu(pill, corner(rest).barPt);
  assert.equal(settings.menu.rows.length, 3, 'Settings has Mute voice, Models and Exit');
  await click(pill, corner(settings, 'settings').rowPt(1));
  await sleep(400);
  const page = await snapshot(pill);
  return { page, c: corner(page, { models: count }) };
}

test('a tap on the Models row opens the Models page, its title and Esc step back to Settings and a click outside shuts both', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const rest = await reply(pill, SHORT, QUERY);
    const { page } = await openModels(pill, rest, 4);
    assert.equal(page.menu.open, true, 'the page is open');
    assert.equal(page.menu.rows.length, 4, 'one tappable row per model');
    assert.equal(page.card[3], rest.card[3] + 107, 'the page is 183 pt tall: 107 pt taller than the closed bar');
    // The title press steps back to Settings: three rows again, 75 pt taller than the closed bar.
    await click(pill, corner(page, { models: 4 }).modelPt, 40);
    await sleep(400);
    const back = await snapshot(pill);
    assert.deepEqual([back.menu.open, back.menu.rows.length, back.card[3]], [true, 3, rest.card[3] + 75], 'the title steps back to Settings and the page stays open');
    // Esc on the Models page steps back one page and never shuts the card or ends the chat.
    const sent = actionCount(pill);
    await click(pill, corner(back, 'settings').rowPt(1));
    await sleep(400);
    await debug(pill, { debug: 'key', name: 'cancel' });
    await sleep(400);
    const esc = await snapshot(pill);
    assert.deepEqual([esc.menu.open, esc.menu.rows.length, !!esc.card], [true, 3, true], 'Esc steps back to Settings');
    assert.ok(!actionsFrom(pill, sent).includes('thread_end'), 'Esc on the page does not end the chat');
    // A click in another app shuts both pages, and the next open starts on Settings, not on Models.
    await click(pill, corner(esc, 'settings').rowPt(1));
    await sleep(400);
    await debug(pill, { debug: 'outside' });
    await sleep(300);
    assert.equal((await snapshot(pill)).menu.open, false, 'both pages are shut');
    const again = await openMenu(pill, corner(await snapshot(pill)).barPt);
    assert.equal(again.menu.rows.length, 3, 'the next open is Settings');
  }, { modelList: MIXED, hiddenModels: [] });
});

test('a tap on a ready model switch sends one hide word, a tap on a connect mark sends one connect word, and Return does what a tap does', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const rest = await reply(pill, SHORT, QUERY);
    const { c } = await openModels(pill, rest, 4);
    // Rows in order: Instant (0), Claude (1), Gemini (2), Codex (3).
    let sent = actionCount(pill);
    await click(pill, c.rowPt(1));
    await sleep(300);
    assert.deepEqual(actionsFrom(pill, sent), ['hide_model_claude'], 'the switch sends one word');
    sent = actionCount(pill);
    await click(pill, c.rowPt(2));
    await sleep(300);
    assert.deepEqual(actionsFrom(pill, sent), ['connect_model_gemini'], 'the connect mark sends one word');
    // Keys: Down lights the next row, Return does what a tap on it does.
    sent = actionCount(pill);
    await press(pill, KEY.down);
    await press(pill, KEY.down);
    await press(pill, KEY.down);
    await press(pill, KEY.enter);
    await sleep(300);
    assert.equal(actionsFrom(pill, sent).length, 1, 'Return on a lit row sends one word');
    assert.equal((await snapshot(pill)).menu.open, true, 'the page stays open');
  }, { modelList: MIXED, hiddenModels: [] });
});

test('a page of nine rows stays eight rows tall and its rows scroll with the keys so the ninth can be tapped', { timeout: 60_000 }, async () => {
  const nine = [entry('instant', 'device', 'ready'), ...['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'].map((x) => entry(`tool${x}`, 'tool', 'ready'))];
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const rest = await reply(pill, SHORT, QUERY);
    const { page, c } = await openModels(pill, rest, 9);
    assert.equal(page.menu.rows.length, 9, 'nine tappable rows');
    // 8 rows and the line show at once: 36 + 265 + 10 = 311 pt, 235 pt taller than the closed bar.
    assert.equal(page.card[3], rest.card[3] + 235, 'the page stays 8 rows tall');
    const top = await snapshot(pill);
    for (let i = 0; i < 8; i += 1) await press(pill, KEY.down);
    await sleep(300);
    const end = await snapshot(pill);
    assert.equal(end.card[3], top.card[3], 'scrolling does not change the height');
    assert.equal(end.menu.hot, 'row8', 'the ninth row is lit');
    // The title row does not move while the rows do.
    assert.deepEqual(end.card.slice(0, 3), top.card.slice(0, 3));
    const sent = actionCount(pill);
    await click(pill, c.rowPt(7));
    await sleep(300);
    const words = actionsFrom(pill, sent);
    assert.ok(words.length === 1 && words[0].startsWith('hide_model_tool'), `a tap on the last visible row sends one word (${words})`);
  }, { modelList: nine, hiddenModels: [] });
});
