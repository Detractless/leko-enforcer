// The search box of the Browse models page on the real bar: a real Mac text box (blinking cursor, lit border,
// select all, copy, cut, paste), and leaving Browse takes it away and gives typing back to the message bar.
// Facts come from the debug pill's snapshot key `browse_box`: open, focused (first responder), blinks (focus in the
// key window with nothing selected, a proxy for a blinking cursor), text, page_text, lit, boxed; and `typer_focused`.
// Written with the build; not run in the queue, only once at the end with the user's yes.
import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { click, corner, debug, openMenu, place, reply, sleep, snapshot, withDebugPill } from '../pill-probe.mjs';

const QUERY = 'What is on my list today?';
const SHORT = 'Two things today.';
const entry = (id, group, state) => ({ id, name: id[0].toUpperCase() + id.slice(1), group, state });
const MIXED = [entry('instant', 'device', 'ready'), entry('claude', 'tool', 'ready'), entry('gemini', 'tool', 'connect'), entry('codex', 'tool', 'ready')];
const key = (pill, code, letter) => debug(pill, { debug: 'footer_key', code, ...(letter ? { letter } : {}) });
const readClipboard = () => execFileSync('pbpaste', { encoding: 'utf8' });
const writeClipboard = (text) => spawnSync('pbcopy', { input: text });

/** On the Add model page: Hugging Face (down three rows, Return) opens Browse. Returns the snapshot once the box is open. */
async function enterBrowse(pill) {
  for (let i = 0; i < 3; i += 1) await key(pill, 125);
  await key(pill, 36);
  let shot = await snapshot(pill);
  for (let i = 0; i < 40 && !(shot.menu.title === 'Browse models' && shot.browse_box.open); i += 1) { await sleep(100); shot = await snapshot(pill); }
  return shot;
}

/** From the resting bar: Settings, Models, Add model, then Browse. Returns the resting snapshot and the Browse one. */
async function openBrowse(pill) {
  const rest = await reply(pill, SHORT, QUERY);
  const settings = await openMenu(pill, corner(rest).barPt);
  await click(pill, corner(settings, 'settings').rowPt(2));
  await sleep(400);
  const models = await snapshot(pill);
  await click(pill, corner(models, { models: 4 }).rowPt(4));
  await sleep(400);
  return { rest, shot: await enterBrowse(pill) };
}

test('the search box is a real text box with a blinking cursor', { timeout: 90_000 }, async () => {
  const saved = readClipboard();
  try {
    await withDebugPill(async (pill) => {
      await place(pill, 'bottom');
      const { shot } = await openBrowse(pill);
      assert.deepEqual([shot.menu.title, shot.menu.width], ['Browse models', 420], 'the wide Browse page is open');
      const box = shot.browse_box;
      assert.deepEqual([box.open, box.focused, box.blinks, shot.key_window], [true, true, true, true], 'a real box has the cursor, blinking, in the key window');
      assert.deepEqual([box.lit, box.boxed, box.text], [true, true, ''], 'the border is lit and the empty box holds nothing (it shows its own hint)');
      // Typing: the words are the box's and the page's, and the keys the box owns are passed on to it, not taken by the page.
      await debug(pill, { debug: 'browse_text', text: 'qwen' });
      let now = (await snapshot(pill)).browse_box;
      assert.deepEqual([now.text, now.page_text], ['qwen', 'qwen'], 'what is typed is what the page searches');
      assert.equal((await key(pill, 123)).used, false, 'the left arrow is left to the box');
      assert.equal((await key(pill, 7, 'x')).used, false, 'a letter is left to the box');
      assert.equal((await key(pill, 36)).used, true, 'Return is the page\'s: it searches now and adds no line break');
      // Select all, copy, cut and paste are the box's own.
      await debug(pill, { debug: 'browse_edit', what: 'select_all' });
      now = (await snapshot(pill)).browse_box;
      assert.equal(now.blinks, false, 'with every letter selected the cursor is not a plain blinking one');
      await debug(pill, { debug: 'browse_edit', what: 'copy' });
      assert.equal(readClipboard(), 'qwen', 'copy puts the words on the clipboard');
      await debug(pill, { debug: 'browse_edit', what: 'cut' });
      now = (await snapshot(pill)).browse_box;
      assert.deepEqual([now.text, now.page_text, now.blinks], ['', '', true], 'cut takes the words out of the box and the page, and the cursor blinks again');
      await debug(pill, { debug: 'browse_edit', what: 'paste' });
      assert.equal((await snapshot(pill)).browse_box.text, 'qwen', 'paste puts them back');
      // A paste is cut to one line of at most 200 characters.
      for (const pasted of ['first line\nsecond line', `${'x'.repeat(5000)}`]) {
        writeClipboard(pasted);
        await debug(pill, { debug: 'browse_edit', what: 'select_all' });
        await debug(pill, { debug: 'browse_edit', what: 'paste' });
        const cut = (await snapshot(pill)).browse_box;
        assert.ok(cut.text.length <= 200 && !cut.text.includes('\n'), 'one line of at most 200 characters');
        assert.equal(cut.text, cut.page_text);
      }
    }, { modelList: MIXED, hiddenModels: [] });
  } finally {
    writeClipboard(saved);
  }
});

test('leaving browse gives typing back to the message bar', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const { rest, shot } = await openBrowse(pill);
    assert.equal(shot.browse_box.open, true, 'the box is there on Browse');
    const gone = (s, why) => assert.deepEqual([s.browse_box.open, s.browse_box.focused, s.browse_box.blinks, s.browse_box.lit, s.browse_box.boxed], [false, false, false, false, false], why);
    // Going back takes the box away at once: no cursor stays over the Add model page.
    const wide = corner(shot, { one: 'browse' });
    await click(pill, { x: wide.backPt.x - (shot.menu.width - 348), y: wide.backPt.y }, 40);
    await sleep(600);
    const back = await snapshot(pill);
    assert.notEqual(back.menu.title, 'Browse models', 'Back leaves Browse');
    gone(back, 'after Back there is no box and no cursor');
    // Closing the bar from Browse: a hold on the bar's top row shuts every page.
    const again = await enterBrowse(pill);
    assert.equal(again.browse_box.open, true, 'Browse opens again with a box');
    await openMenu(pill, corner(again, { one: 'browse' }).barPt);
    await sleep(600);
    const closed = await snapshot(pill);
    gone(closed, 'after the pages are shut there is no box and no cursor');
    assert.equal(closed.typing_field, true, 'the message bar still has its box');
    assert.equal(closed.typer_focused, rest.typer_focused, 'the message bar\'s box has its typing back as it was before Browse');
  }, { modelList: MIXED, hiddenModels: [] });
});
