// The text rows of the Add model API key form on the real bar: the lit text row is a real one-line Mac text box
// (blinking cursor, select all, copy, cut, paste, one line, a limit), the Key row is a password box that shows dots
// and gives nothing to copy, and leaving the form takes the box away and gives typing back to the message bar.
// Facts come from the debug pill's snapshot key `form_box`: row (the lit row's name), lines (the form's drawn
// lines, the key only as dots), text {open, focused, blinks, text} and key {open, focused, secure, len}. The key's
// own words are never in the snapshot. Hooks: form_text, form_key_text, form_edit, footer_key.
// Written with the build; not run in the queue, only once at the end with the user's yes.
// Start it with LEKO_PILL_BIN=target/ladder/debug/leko-pill node --test tests/ui/native/cards/pill-native-add-form.test.mjs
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
const SECRET = 'sk-test-secret-0123456789';

/** Waits until the snapshot's form box says `row` is lit and a box of `kind` is open. */
async function until(pill, row, kind) {
  let shot = await snapshot(pill);
  for (let i = 0; i < 40 && !(shot.form_box.row === row && shot.form_box[kind].open); i += 1) { await sleep(100); shot = await snapshot(pill); }
  return shot;
}

/** From the resting bar: Settings, Models, Add model, then the API key form (its first row is the service). */
async function openForm(pill, downs = 1) {
  const rest = await reply(pill, SHORT, QUERY);
  const settings = await openMenu(pill, corner(rest).barPt);
  await click(pill, corner(settings, 'settings').rowPt(2));
  await sleep(400);
  const models = await snapshot(pill);
  await click(pill, corner(models, { models: 4 }).rowPt(4));
  await sleep(400);
  return { rest, shot: await enterForm(pill, downs) };
}

/** On the Add model page with no row lit: Down lights "API key", the first row (more Downs go further down), and Return opens its form. */
async function enterForm(pill, downs = 1) {
  for (let i = 0; i < downs; i += 1) await key(pill, 125);
  await key(pill, 36);
  await sleep(600);
  return snapshot(pill);
}

/** From the open form, on its first row: down to the Key row, with the password box open. */
async function toKeyRow(pill) {
  await key(pill, 125);
  await until(pill, 'Model name', 'text');
  await key(pill, 125);
  return (await until(pill, 'Key', 'key')).form_box;
}

test('a form row is a real text box with a blinking cursor and a selection', { timeout: 120_000 }, async () => {
  const saved = readClipboard();
  try {
    await withDebugPill(async (pill) => {
      await place(pill, 'bottom');
      const { shot } = await openForm(pill);
      assert.equal(shot.menu.title, 'API key', 'the API key form is open');
      assert.equal(shot.form_box.text.open || shot.form_box.key.open, false, 'the service row takes no box');
      await key(pill, 125); // down to the Model name row
      const lit = (await until(pill, 'Model name', 'text')).form_box;
      assert.equal(lit.row, 'Model name', 'the box sits in the lit row');
      assert.deepEqual([lit.text.open, lit.text.focused, lit.text.blinks, lit.key.open], [true, true, true, false], 'the lit text row has a real box with the cursor, blinking');
      assert.ok(lit.lines.every((line) => !line.includes('|')), 'no painted bar character');
      await debug(pill, { debug: 'form_text', text: 'gpt-4o' });
      let now = (await snapshot(pill)).form_box;
      assert.equal(now.text.text, 'gpt-4o');
      assert.equal((await key(pill, 123)).used, false, 'the left arrow is left to the box');
      assert.equal((await key(pill, 7, 'x')).used, false, 'a letter is left to the box');
      await debug(pill, { debug: 'form_edit', what: 'select_all' });
      assert.equal((await snapshot(pill)).form_box.text.blinks, false, 'with every letter selected the cursor is not a plain blinking one');
      await debug(pill, { debug: 'form_edit', what: 'copy' });
      assert.equal(readClipboard(), 'gpt-4o', 'copy puts the words on the clipboard');
      await debug(pill, { debug: 'form_edit', what: 'cut' });
      now = (await snapshot(pill)).form_box;
      assert.deepEqual([now.text.text, now.text.blinks], ['', true], 'cut empties the box and the cursor blinks again');
      await debug(pill, { debug: 'form_edit', what: 'paste' });
      assert.equal((await snapshot(pill)).form_box.text.text, 'gpt-4o', 'paste puts the words back');
      // A paste is one line and at most the field's limit.
      for (const pasted of ['first line\nsecond line', 'x'.repeat(5000)]) {
        writeClipboard(pasted);
        await debug(pill, { debug: 'form_edit', what: 'select_all' });
        await debug(pill, { debug: 'form_edit', what: 'paste' });
        const cut = (await snapshot(pill)).form_box.text.text;
        assert.ok(cut.length <= 500 && !cut.includes('\n'), 'one line, cut to the limit');
      }
      // Tab leaves the box for the next row at once.
      assert.equal((await key(pill, 48)).used, true, 'Tab is the form\'s');
    }, { modelList: MIXED, hiddenModels: [] });
  } finally {
    writeClipboard(saved);
  }
});

test('the key row shows dots and gives nothing to copy', { timeout: 120_000 }, async () => {
  const saved = readClipboard();
  try {
    await withDebugPill(async (pill) => {
      await place(pill, 'bottom');
      await openForm(pill);
      const lit = await toKeyRow(pill);
      assert.deepEqual([lit.row, lit.key.open, lit.key.focused, lit.key.secure, lit.text.open], ['Key', true, true, true, false], 'the Key row has a password box with the cursor');
      writeClipboard('before');
      await debug(pill, { debug: 'form_key_text', text: SECRET });
      const { buf, at, ...typed } = await snapshot(pill);
      assert.equal(typed.form_box.key.len, SECRET.length, 'the box holds the letters');
      assert.ok(!JSON.stringify(typed).includes(SECRET), 'the key is nowhere in the snapshot');
      assert.ok(!pill.output().includes(SECRET) && !pill.errors().includes(SECRET), 'the key is in nothing the pill printed');
      assert.equal(typed.form_box.lines[2], 'Key:', 'under the password box the row paints only its name and colon');
      // Select all, copy and cut are sent the way the Edit menu sends them: the password box gives nothing.
      await debug(pill, { debug: 'form_edit', what: 'select_all' });
      await debug(pill, { debug: 'form_edit', what: 'copy' });
      assert.ok(!readClipboard().includes(SECRET), 'a password box gives nothing to copy');
      await debug(pill, { debug: 'form_edit', what: 'cut' });
      assert.ok(!readClipboard().includes(SECRET), 'a password box gives nothing to cut');
      // One row up the box is gone and the row itself shows the key, as dots only.
      await debug(pill, { debug: 'form_key_text', text: SECRET });
      await key(pill, 126);
      const up = (await until(pill, 'Model name', 'text')).form_box;
      assert.deepEqual([up.key.open, up.key.len], [false, 0], 'the password box is gone, empty');
      assert.match(up.lines[2], /^Key: •+$/, 'the key is only dots');
    }, { modelList: MIXED, hiddenModels: [] });
  } finally {
    writeClipboard(saved);
  }
});

test('an empty row shows its own hint and the key cursor matches the others', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    await openForm(pill);
    await key(pill, 125); // down to the Model name row
    const text = (await until(pill, 'Model name', 'text')).form_box;
    assert.equal(text.text.text, '', 'the Model name box is empty');
    // Snapshot key form_box.text.look / form_box.key.look: {hint, cursor}, the cursor as sRGB [r, g, b, a]. Never the words.
    assert.equal(text.text.look.hint, 'as the service names it', 'an empty Model name row shows its own hint');
    assert.notEqual(text.text.look.hint, 'Type a message...', 'never the message bar\'s hint');
    assert.ok(Array.isArray(text.text.look.cursor) && text.text.look.cursor.length === 4, 'the Model name box has a cursor color');
    await key(pill, 125); // down to the Key row
    const secret = (await until(pill, 'Key', 'key')).form_box;
    assert.equal(secret.key.len, 0, 'the Key box is empty');
    assert.equal(secret.key.look.hint, 'paste your key', 'an empty Key row shows its own hint');
    assert.notEqual(secret.key.look.hint, 'Type a message...', 'the Key box does not carry the message bar\'s hint');
    assert.ok(Array.isArray(secret.key.look.cursor), 'the Key box has a cursor to read');
    assert.deepEqual(secret.key.look.cursor, text.text.look.cursor, 'the Key cursor is the same color as the Model name cursor, not Mac blue');
    assert.ok(!JSON.stringify(secret).includes(SECRET) && !pill.output().includes(SECRET), 'no key words are anywhere in what was read');
  }, { modelList: MIXED, hiddenModels: [] });
});

test('a form that starts with a text row opens with no cursor and the file row takes a path', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    // The Command-line tool form (two Downs light its row on the Add model page): it opens with no text box.
    const { shot } = await openForm(pill, 2);
    assert.equal(shot.menu.title, 'Command-line tool', 'the tool form is open');
    assert.deepEqual([shot.form_box.text.open, shot.form_box.key.open, shot.form_box.text.focused], [false, false, false], 'no text box and no cursor until a row is picked');
    assert.deepEqual(shot.form_box.lines, ['Name:', 'Command:', 'Add'], 'every row shows only its name and colon; no hint is drawn beside a row without the cursor');
    // A letter at rest is not typed anywhere.
    await key(pill, 7, 'x');
    assert.deepEqual((await snapshot(pill)).form_box.lines, ['Name:', 'Command:', 'Add'], 'a letter typed at rest goes nowhere');
    // Down opens the Name box with the cursor in it.
    await key(pill, 125);
    const name = (await until(pill, 'Name', 'text')).form_box;
    assert.deepEqual([name.text.open, name.text.focused, name.text.blinks], [true, true, true], 'Down puts the cursor in the Name box');
    assert.equal(name.text.look.hint, 'shown in your list', 'the Name box shows its own hint');
  }, { modelList: MIXED, hiddenModels: [] });
  // The File form (a fresh bar: four Downs light its row on the Add model page): letters go in and the hint shows while empty.
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const { shot: file } = await openForm(pill, 4);
    assert.equal(file.menu.title, 'File on this Mac', 'the file form is open');
    assert.equal(file.form_box.text.open, false, 'the file form opens with no cursor either');
    await key(pill, 125);
    const empty = (await until(pill, 'File', 'text')).form_box;
    assert.equal(empty.text.text, '', 'the File box is empty');
    assert.equal(empty.text.look.hint, 'path to a .gguf file', 'an empty File row shows its hint');
    await debug(pill, { debug: 'form_text', text: '/data/made-up/model.gguf' });
    const typed = (await snapshot(pill)).form_box;
    assert.equal(typed.text.text, '/data/made-up/model.gguf', 'the File row takes the typed path');
    // One row down the box is gone and the row itself shows the path.
    await key(pill, 125);
    await sleep(400);
    const held = (await snapshot(pill)).form_box;
    assert.equal(held.text.open, false, 'the box left the File row');
    assert.ok(held.lines[0].includes('model.gguf'), 'the form holds the path');
  }, { modelList: MIXED, hiddenModels: [] });
});

test('leaving the form takes the box away and gives typing back',{ timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const { rest } = await openForm(pill);
    assert.equal((await toKeyRow(pill)).key.open, true, 'the key box is there');
    await debug(pill, { debug: 'form_key_text', text: SECRET });
    const gone = (s, why) => assert.deepEqual([s.form_box.text.open, s.form_box.text.focused, s.form_box.key.open, s.form_box.key.focused, s.form_box.key.len], [false, false, false, false, 0], why);
    // Escape steps back one page: the box is gone, empty, and no cursor stays over the Add model page.
    assert.equal((await key(pill, 53)).used, false, 'Escape is not the box\'s and not the form\'s: it goes on to step back');
    await debug(pill, { debug: 'key', name: 'cancel' });
    await sleep(600);
    const back = await snapshot(pill);
    assert.notEqual(back.menu.title, 'API key', 'Escape leaves the form');
    gone(back, 'after Escape there is no box and the key is wiped');
    // Closing the bar from the form, with the password box open: a hold on the bar's top row shuts every page.
    const again = await enterForm(pill);
    assert.equal(again.menu.title, 'API key', 'the form opens again');
    assert.equal((await toKeyRow(pill)).key.open, true, 'with its password box');
    await debug(pill, { debug: 'form_key_text', text: SECRET });
    await openMenu(pill, corner(await snapshot(pill), { one: 'form' }).barPt);
    await sleep(600);
    const closed = await snapshot(pill);
    gone(closed, 'after the pages are shut there is no box');
    assert.equal(closed.typing_field, true, 'the message bar still has its box');
    assert.equal(closed.typer_focused, rest.typer_focused, 'the message bar\'s box has its typing back as it was');
  }, { modelList: MIXED, hiddenModels: [] });
});
