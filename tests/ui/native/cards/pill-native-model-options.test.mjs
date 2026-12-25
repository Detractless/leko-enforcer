// A model's own page on the real bar: a real right-click on a model row of the Models page opens it, with the
// model's name as the title and the rows "Get info" and "Remove" under it; stepping back shows the model still listed.
// Written with the build; not run in the queue, only once at the end with the user's yes.
import test from 'node:test';
import assert from 'node:assert/strict';
import { actionCount, actionsFrom, click, corner, debug, openMenu, place, reply, rightClick, sleep, snapshot, withDebugPill } from '../pill-probe.mjs';

const QUERY = 'What is on my list today?';
const SHORT = 'Two things today.';
const entry = (id, group, state) => ({ id, name: id[0].toUpperCase() + id.slice(1), group, state });
const MIXED = [entry('instant', 'device', 'ready'), entry('claude', 'tool', 'ready'), entry('gemini', 'tool', 'connect'), entry('codex', 'tool', 'ready')];
const labels = (shot) => shot.menu.rows.map((r) => r.label);

test('a right-click on a model opens its own page and removes nothing', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const rest = await reply(pill, SHORT, QUERY);
    // A right-click on the bar itself opens nothing. Settings opens with a hold, the Models page with a tap on its row.
    const none = await rightClick(pill, corner(rest).barPt);
    assert.deepEqual([none.menu.open, none.menu.list, none.card[3]], [false, 'Folded', rest.card[3]], 'a right-click on the bar opens nothing');
    const settings = await openMenu(pill, corner(rest).barPt);
    await click(pill, corner(settings, 'settings').rowPt(2));
    await sleep(400);
    const models = await snapshot(pill);
    assert.deepEqual([models.menu.title, models.menu.rows.length], ['Models', 5], 'the Models page lists four models and Add model');
    const sent = actionCount(pill);
    // A real right-click on the Codex row (row 3): the list moves away and the model's own page stands in its place.
    const page = await rightClick(pill, corner(models, { models: 4 }).rowPt(3));
    assert.equal(page.menu.open, true, 'the right-click is not taken as a press on the bar: the page stays open');
    assert.equal(page.menu.title, 'Codex', 'the title is the name of the model');
    assert.deepEqual(labels(page), ['Get info', 'Remove'], 'the two rows under the title');
    assert.equal(page.card[3], rest.card[3] + 43, 'the page is 119 pt tall: 43 pt taller than the closed bar');
    // "Get info" opens the Info page: three quiet lines, no row to tap, 109 pt tall.
    await click(pill, corner(page, { one: 'model' }).rowPt(0));
    await sleep(400);
    const info = await snapshot(pill);
    assert.deepEqual([info.menu.title, info.menu.rows.length, info.card[3]], ['Info', 0, rest.card[3] + 33], 'the Info page holds no row to tap');
    // The back arrow steps back one page at a time: from Info to the model's page, then to Models.
    await click(pill, corner(info, { one: 'info' }).backPt, 40);
    await sleep(400);
    const again = await snapshot(pill);
    assert.deepEqual([again.menu.title, labels(again)], ['Codex', ['Get info', 'Remove']], 'back from Info is the page of the same model');
    await click(pill, corner(again, { one: 'model' }).backPt, 40);
    await sleep(400);
    const back = await snapshot(pill);
    assert.deepEqual([back.menu.open, back.menu.title, back.menu.rows.length], [true, 'Models', 5], 'the model is still listed: four models and Add model');
    assert.deepEqual(actionsFrom(pill, sent), [], 'nothing was sent, so nothing was removed');
  }, { modelList: MIXED, hiddenModels: [] });
});

test('a right-click on a model in the bar\'s own list opens its page and picks nothing', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const rest = await reply(pill, SHORT, QUERY);
    await click(pill, corner(rest).modelPt);
    await sleep(400);
    const list = await snapshot(pill);
    assert.equal(list.menu.list, 'Models', 'a click on the model button opens the bar\'s own list');
    // The rows of the list are found by where the pointer lights them, so this test holds no row heights.
    const top = list.card[1] + list.card[3] - 44 - list.menu.top_h;
    const lit = {};
    for (let y = top + 34; y < top + list.menu.top_h; y += 8) {
      await debug(pill, { debug: 'mouse', kind: 'moved', x: list.card[0] + 186, y });
      const { hot } = (await debug(pill, { debug: 'snapshot' })).menu;
      if (hot !== 'none') lit[hot] ??= y + 4;
    }
    // Gemini is not set up, so the list holds Claude (row 0) and Codex (row 1).
    assert.deepEqual(Object.keys(lit), ['row0', 'row1'], 'the pointer lights the two rows of the list');
    const sent = actionCount(pill);
    const page = await rightClick(pill, { x: list.card[0] + 186, y: lit.row1 });
    assert.deepEqual([page.menu.list, page.menu.title, labels(page), page.menu.model], ['Menu', 'Codex', ['Get info', 'Remove'], rest.menu.model], 'the page of that model opens and the shown model stays');
    assert.equal(page.card[3], rest.card[3] + 43, 'the page is 119 pt tall, as from the Models page');
    await click(pill, corner(page, { one: 'model' }).backPt, 40);
    await sleep(400);
    const back = await snapshot(pill);
    assert.deepEqual([back.menu.open, back.menu.title], [true, 'Models'], 'the back arrow steps to the Models page');
    assert.deepEqual(actionsFrom(pill, sent), [], 'the right-click picked no model and sent nothing');
  }, { modelList: MIXED, hiddenModels: [] });
});
