// A model's own page on the real bar: a real right-click on a model row of the Models page opens it, with the
// model's name as the title and the rows "Get info" and "Remove" under it; stepping back shows the model still listed.
// Written with the build; not run in the queue, only once at the end with the user's yes.
import test from 'node:test';
import assert from 'node:assert/strict';
import { actionCount, actionsFrom, click, corner, openMenu, place, reply, sleep, snapshot, withDebugPill } from '../pill-probe.mjs';

const QUERY = 'What is on my list today?';
const SHORT = 'Two things today.';
const entry = (id, group, state) => ({ id, name: id[0].toUpperCase() + id.slice(1), group, state });
const MIXED = [entry('instant', 'device', 'ready'), entry('claude', 'tool', 'ready'), entry('gemini', 'tool', 'connect'), entry('codex', 'tool', 'ready')];
const labels = (shot) => shot.menu.rows.map((r) => r.label);

test('a right-click on a model opens its own page and removes nothing', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const rest = await reply(pill, SHORT, QUERY);
    // Settings opens with a right-click on the bar, the Models page with a tap on its row.
    const settings = await openMenu(pill, corner(rest).barPt);
    await click(pill, corner(settings, 'settings').rowPt(1));
    await sleep(400);
    const models = await snapshot(pill);
    assert.deepEqual([models.menu.title, models.menu.rows.length], ['Models', 5], 'the Models page lists four models and Add model');
    const sent = actionCount(pill);
    // A real right-click on the Codex row (row 3): the list moves away and the model's own page stands in its place.
    const page = await openMenu(pill, corner(models, { models: 4 }).rowPt(3));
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
