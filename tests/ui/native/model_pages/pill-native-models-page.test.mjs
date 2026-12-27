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
/** Presses Down until row `want` is lit, at most `most` times; returns the row lit at the end. */
async function lightRow(pill, want, most) {
  let hot = (await snapshot(pill)).menu.hot;
  for (let i = 0; i < most && hot !== want; i += 1) {
    await press(pill, KEY.down);
    await sleep(60);
    hot = (await snapshot(pill)).menu.hot;
  }
  return hot;
}

/** Opens Settings with a full hold on the bar, then the Models page with a tap on the "Models" row. */
async function openModels(pill, rest, count) {
  const settings = await openMenu(pill, corner(rest).barPt);
  assert.equal(settings.menu.rows.length, 4, 'Settings has Voice, Time style, Models and Exit');
  await click(pill, corner(settings, 'settings').rowPt(2));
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
    assert.equal(page.menu.rows.length, 5, 'one tappable row per model and the Add model row');
    assert.equal(page.card[3], rest.card[3] + 148, 'the page is 224 pt tall: 148 pt taller than the closed bar');
    // A click on the back arrow steps back to Settings: four rows again, 107 pt taller than the closed bar.
    await click(pill, corner(page, { models: 4 }).backPt, 40);
    await sleep(400);
    const back = await snapshot(pill);
    assert.deepEqual([back.menu.open, back.menu.rows.length, back.card[3]], [true, 4, rest.card[3] + 107], 'the title steps back to Settings and the page stays open');
    // Esc on the Models page steps back one page and never shuts the card or ends the chat.
    const sent = actionCount(pill);
    await click(pill, corner(back, 'settings').rowPt(2));
    await sleep(400);
    await debug(pill, { debug: 'key', name: 'cancel' });
    await sleep(400);
    const esc = await snapshot(pill);
    assert.deepEqual([esc.menu.open, esc.menu.rows.length, !!esc.card], [true, 4, true], 'Esc steps back to Settings');
    assert.ok(!actionsFrom(pill, sent).includes('thread_end'), 'Esc on the page does not end the chat');
    // A click in another app leaves the pages open. Esc shuts both, and the next open starts on Settings, not on Models.
    await click(pill, corner(esc, 'settings').rowPt(2));
    await sleep(400);
    const outside = await debug(pill, { debug: 'outside' });
    await sleep(300);
    assert.deepEqual([outside.heard, (await snapshot(pill)).menu.open], [false, true], 'a click in another app is not heard and the page stays open');
    await debug(pill, { debug: 'key', name: 'cancel' });
    await sleep(400);
    await debug(pill, { debug: 'key', name: 'cancel' });
    await sleep(400);
    assert.equal((await snapshot(pill)).menu.open, false, 'both pages are shut');
    const again = await openMenu(pill, corner(await snapshot(pill)).barPt);
    assert.equal(again.menu.rows.length, 4, 'the next open is Settings');
  }, { modelList: MIXED, hiddenModels: [] });
});

test('a tap on a ready model switch sends one hide word, a tap on a connect mark sends one connect word, and Return does what a tap does', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const rest = await reply(pill, SHORT, QUERY);
    const { c } = await openModels(pill, rest, 4);
    // Rows in order: Instant (0), Claude (1), Gemini (2), Codex (3), Add model (4).
    let sent = actionCount(pill);
    await click(pill, c.rowPt(1));
    await sleep(300);
    assert.deepEqual(actionsFrom(pill, sent), ['hide_model_claude'], 'the switch sends one word');
    sent = actionCount(pill);
    await click(pill, c.rowPt(2));
    await sleep(300);
    assert.deepEqual(actionsFrom(pill, sent), ['connect_model_gemini'], 'the connect mark sends one word');
    // Keys: Down lights the next row (and wraps), Return does what a tap on the lit row does.
    sent = actionCount(pill);
    assert.equal(await lightRow(pill, 'row3', 6), 'row3', 'Down reaches the Codex row');
    await press(pill, KEY.enter);
    await sleep(300);
    assert.deepEqual(actionsFrom(pill, sent), ['hide_model_codex'], 'Return on a lit row sends one word');
    assert.equal((await snapshot(pill)).menu.open, true, 'the page stays open');
  }, { modelList: MIXED, hiddenModels: [] });
});

test('a page of nine models stays eight rows tall and its rows scroll with the keys so the ninth can be tapped', { timeout: 60_000 }, async () => {
  const nine = [entry('instant', 'device', 'ready'), ...['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'].map((x) => entry(`tool${x}`, 'tool', 'ready'))];
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const rest = await reply(pill, SHORT, QUERY);
    const { page, c } = await openModels(pill, rest, 9);
    assert.equal(page.menu.rows.length, 10, 'nine models and the Add model row are tappable');
    // 8 rows and both lines show at once: 36 + 274 + 10 = 320 pt, 244 pt taller than the closed bar.
    assert.equal(page.card[3], rest.card[3] + 244, 'the page stays 8 rows tall');
    const top = await snapshot(pill);
    assert.equal(await lightRow(pill, 'row9', 12), 'row9', 'Down reaches the last row, Add model');
    await sleep(300);
    const end = await snapshot(pill);
    assert.equal(end.card[3], top.card[3], 'scrolling does not change the height');
    // The title row does not move while the rows do.
    assert.deepEqual(end.card.slice(0, 3), top.card.slice(0, 3));
    // Scrolled to the end the rows stand 2 rows (64 pt) higher, so the ninth model is in reach just above Add model.
    const sent = actionCount(pill);
    const ninth = c.rowPt(8);
    await click(pill, { x: ninth.x, y: ninth.y - 64 });
    await sleep(300);
    assert.deepEqual(actionsFrom(pill, sent), ['hide_model_toolh'], 'a tap on the ninth model sends one word');
  }, { modelList: nine, hiddenModels: [] });
});
