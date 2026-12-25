// The flush footer of the reply card: option cells along the card's bottom edge. Runs against a live
// debug pill on screen. The unit rules (layout, wrap, payload, state) are in the pill's Rust tests.
import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { ROOT, click, corner, debug, footprintBytes, openMenu, actionsFrom, outputLines, place, reply, scratch, sleep, snapshot, startDebugPill, waitFor, withDebugPill } from '../pill-probe.mjs';

const MB = 1024 * 1024;
const W = 372; // the card column's width in points
const BACK = W - 54; // the middle of the back arrow: both 28 pt arrows sit side by side at the right end
const NODE = 'ask_target_kind';
const MAEVE = readFileSync(join(ROOT, 'voice_rs/dialogue/maeve.toml'), 'utf8');
/** The real options of one maeve.toml question, in order. */
const realOptions = (node) => [...MAEVE.split(`[node.${node}]`)[1].split('\n[node.')[0].matchAll(/^id = "([^"]+)"\nlabel = "([^"]+)"\nmode = "([^"]+)"/gm)].map(([, id, label, mode]) => ({ id, label, mode }));
const TARGET = realOptions(NODE);
const LADDER = TARGET.map((o) => o.label);
// The real target question is Apps, Websites and Whole Device; FOUR adds a type cell for the typing checks.
const FOUR = [...TARGET, { id: 'type', label: 'Something else', mode: 'type' }];

const UPLOAD = [{ id: 'list', label: 'Upload a list', mode: 'upload' }];
const ASK = 'What do you want to block?';
const front = () => spawnSync('lsappinfo', ['info', '-only', 'name', spawnSync('lsappinfo', ['front'], { encoding: 'utf8' }).stdout.trim()], { encoding: 'utf8' }).stdout.trim();
const cpuMs = (pid) => { const [m, s] = spawnSync('ps', ['-o', 'time=', '-p', String(pid)], { encoding: 'utf8' }).stdout.trim().split(':'); return Math.round((Number(m) * 60 + Number(s)) * 1000); };
const inputIdleS = () => Number(/"HIDIdleTime" = (\d+)/.exec(spawnSync('ioreg', ['-c', 'IOHIDSystem', '-d', '4'], { encoding: 'utf8' }).stdout)?.[1] || 0) / 1e9;
const rawLines = (pill, action) => pill.output().split('\n').filter((l) => l.includes(`"action":"${action}"`));
const closeCard = async (pill) => { pill.send({ type: 'card_dismiss' }); await sleep(1500); };
/** A global point on the footer, `x` points from the card's left edge. */
const cell = (s, x) => ({ x: s.card[0] + x, y: s.card[1] + s.footer.top + 15 });

/** One reply card with a footer, the way leko-voice sends it. */
async function ask(pill, options, { query = 'Block it', text = ASK } = {}) {
  pill.send({ type: 'state', state: 'thinking', query });
  pill.send({ type: 'reply_card', text, query, duration_ms: 200, ...(options ? { footer: { node: NODE, options } } : {}) });
  await sleep(900);
  return snapshot(pill);
}

/** A debug pill with extra environment, for the picker test. */
async function withEnvPill(env, body) {
  const dir = scratch();
  const pill = startDebugPill(dir, env);
  try {
    if (!(await waitFor(() => pill.output().includes('"check"'), 5000))) throw new Error(`pill did not start: ${pill.errors()}`);
    await sleep(300);
    return await body(pill);
  } finally {
    pill.close();
    await Promise.race([pill.exited, sleep(3000)]);
    pill.kill();
    rmSync(dir, { recursive: true, force: true });
  }
}

test('the target question shows the real ladder labels', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    // The same two turns with no footer at all: the reference for what the bubbles must look like.
    await ask(pill, null);
    pill.send({ type: 'state', state: 'thinking', query: 'A website' });
    pill.send({ type: 'reply_card', text: 'Done.', query: 'A website', duration_ms: 200 });
    await sleep(900);
    const plain = await snapshot(pill);
    await closeCard(pill);

    const withFooter = await ask(pill, TARGET);
    assert.equal(withFooter.footer.options, 3, 'the footer has the three real target options');
    // Three options that fit are plain chips, one per option, with no counter and no chevrons.
    assert.deepEqual([LADDER, withFooter.footer.texts], [['Apps', 'Websites', 'Whole Device'], ['Apps', 'Websites', 'Whole Device']], 'the ladder labels, as three plain chips');
    await closeCard(pill);
    // Four website options do not fit: one chip with its counter between two chevrons; the right one steps on.
    const sites = await ask(pill, realOptions('ask_website_kind'));
    assert.deepEqual(sites.footer.texts.slice(1), ['‹', '›'], 'a long question shows chevrons around one chip');
    await click(pill, cell(sites, W - 24));
    const long = (await snapshot(pill)).footer.texts[0];
    assert.ok(long === 'Topic-Detected Websites 2/4' || /^Topic.*… 2\/4$/.test(long), `a long label stays whole or ends in an ellipsis with its counter: ${long}`);
    // Like for like: one question on a fresh card, without and then with a footer.
    await closeCard(pill);
    const first = await ask(pill, null);
    await closeCard(pill);
    const again = await ask(pill, TARGET);
    assert.equal(again.layers.bubbles, first.layers.bubbles, 'a footer adds no bubble and no button layer');
    assert.equal(again.content_h, first.content_h, 'a footer adds nothing to the thread');

    const APPS_CHIP = 40; // the first plain chip ("Apps") spans x 12 to 68
    await click(pill, cell(again, APPS_CHIP));
    const line = '{"action":"footer_pick","node":"ask_target_kind","id":"apps"}';
    await waitFor(() => rawLines(pill, 'footer_pick').length > 0, 3000);
    assert.deepEqual(rawLines(pill, 'footer_pick'), [line], 'one footer_pick line with the node and the id');
    await click(pill, cell(again, APPS_CHIP));
    await click(pill, cell(again, APPS_CHIP));
    await sleep(300);
    assert.equal(rawLines(pill, 'footer_pick').length, 1, 'later clicks send nothing');

    // Voice answers the pick as an ordinary turn: the user bubble shows only the answer text.
    pill.send({ type: 'state', state: 'thinking', query: 'A website' });
    pill.send({ type: 'reply_card', text: 'Done.', query: 'A website', duration_ms: 200 });
    await sleep(900);
    const picked = await snapshot(pill);
    assert.equal(picked.footer.options, 0, 'the next reply has no footer');
    assert.deepEqual([picked.layers.bubbles, picked.content_h, picked.turns], [plain.layers.bubbles, plain.content_h, plain.turns], 'the picked answer is a plain bubble, like a spoken one');
    console.log('no buttons in bubbles and a picked answer is a plain bubble: ok');
  });
});

test('the panel takes keys only while typing and the front app stays in front', { timeout: 120_000 }, async () => {
  for (const file of readdirSync(join(ROOT, 'ui/src/native/footer')).filter((f) => f.endsWith('.rs'))) {
    assert.doesNotMatch(readFileSync(join(ROOT, 'ui/src/native/footer', file), 'utf8'), /activateIgnoringOtherApps/, `${file} never activates the app`);
  }
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const frontBefore = front();
    const shown = await ask(pill, FOUR);
    assert.deepEqual([shown.key_window, shown.can_be_key], [false, false], 'with a footer showing, the panel is not key');
    const lines = () => outputLines(pill).filter((l) => l.action === 'footer_text');

    // Back from the first option wraps to the last one, a type option. Clicking it opens the input.
    await click(pill, cell(shown, BACK));
    assert.match((await snapshot(pill)).footer.texts[0], /^Something else 4\/4$/);
    await click(pill, cell(shown, W / 2));
    let s = await snapshot(pill);
    assert.deepEqual([s.typing_field, s.can_be_key], [true, true], 'type mode puts the caret in the typing line and allows key');
    assert.equal(await waitFor(async () => (await snapshot(pill)).key_window, 2000), true, 'the panel is key while typing');
    assert.equal(front(), frontBefore, 'the front app is still the same app');

    // Nothing is folded open, so Escape shuts the bar back to the pill (open-in-place) and gives the keys up.
    const before = outputLines(pill).filter((l) => l.action).length;
    await debug(pill, { debug: 'footer_key', code: 53 });
    await sleep(1500); // the shrink takes 0.24 s; a stop flash after a busy reply lasts 1.2 s
    s = await snapshot(pill);
    assert.deepEqual([s.typing_field, s.key_window, s.can_be_key, s.card], [false, false, false, null], 'Escape shuts the bar and gives key up');
    assert.notEqual(s.anchor.capsule, null, 'the pill is drawn again once the bar has shrunk');
    const said = actionsFrom(pill, before);
    assert.deepEqual([said.filter((a) => a === 'thread_end').length, said.includes('app_exit')], [1, false], 'Escape sends thread_end once and never app_exit');
    assert.equal(lines().length, 0, 'Escape sends no typed text');
    assert.equal(front(), frontBefore, 'still the same front app');

    // The bar comes back with a new reply; the type option opens the typing line again.
    const again = await ask(pill, FOUR);
    await click(pill, cell(again, BACK));
    await click(pill, cell(again, W / 2));
    await debug(pill, { debug: 'footer_key', code: 36 });
    assert.equal(lines().length, 0, 'an empty box sends nothing');
    assert.equal((await snapshot(pill)).typing_field, true, 'an empty box stays open');
    await debug(pill, { debug: 'footer_text', text: 'my own list' });
    await debug(pill, { debug: 'footer_key', code: 36 });
    assert.deepEqual(rawLines(pill, 'footer_text'), ['{"action":"footer_text","node":"ask_target_kind","id":"type","text":"my own list"}'], 'Enter sends one footer_text line');
    s = await snapshot(pill);
    assert.deepEqual([s.key_window, s.can_be_key], [false, false], 'a sent answer gives key up');

    // A barge-in closes type mode and gives up key focus.
    await closeCard(pill);
    const next = await ask(pill, FOUR);
    await click(pill, cell(next, BACK));
    await click(pill, cell(next, W / 2));
    assert.equal((await snapshot(pill)).typing_field, true, 'type mode is open again');
    pill.send({ type: 'state', state: 'listening' });
    await sleep(500);
    s = await snapshot(pill);
    assert.deepEqual([s.key_window, s.can_be_key], [false, false], 'a new spoken turn gives key focus up');
    assert.equal(front(), frontBefore, 'the front app never changed');

    // The click-through rule still holds: away from the card and the pill, clicks pass through.
    await closeCard(pill);
    const far = (await snapshot(pill)).visible;
    await debug(pill, { debug: 'mouse', kind: 'moved', x: far[0] + 8, y: far[1] + 8 });
    assert.equal((await snapshot(pill)).ignores_mouse, true, 'the panel lets clicks through away from the card');
    console.log('the panel takes keys only while typing and the front app stays in front: ok');
  });
});

test('the Settings page takes the keys so Esc can shut it, the arrows and Return work its rows, typing is swallowed and the keys go back', { timeout: 60_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const frontBefore = front();
    const rest = await reply(pill, 'A short answer.', 'A question?');
    const keys = async () => { const s = await snapshot(pill); return [s.key_window, s.can_be_key]; };
    const isKey = (want) => waitFor(async () => (await snapshot(pill)).key_window === want, 2000);
    assert.deepEqual(await keys(), [false, false], 'a plain reply leaves the keys with the front app');
    const sent = outputLines(pill).length;

    // The typing line was not in use: the look takes the keys, and hands them back when it shuts.
    assert.equal((await openMenu(pill, corner(rest).barPt)).menu.open, true, 'a full hold opens the settings look');
    assert.equal(await isKey(true), true, 'the settings look takes the keys');
    assert.equal(front(), frontBefore, 'the front app is still the same app');
    for (const [name, key] of [['Enter with no row lit', { code: 36 }], ['a letter', { code: 0, letter: 'a' }], ['Down', { code: 125 }]]) {
      assert.equal((await debug(pill, { debug: 'footer_key', ...key })).used, true, `${name} is swallowed`);
    }
    assert.equal((await snapshot(pill)).menu.open, true, 'and the settings look stays open');
    assert.equal(outputLines(pill).slice(sent).filter((l) => l.action).length, 0, 'Down only lit a row: nothing was sent');
    assert.equal((await debug(pill, { debug: 'footer_key', code: 53 })).used, false, 'Esc is not swallowed: it goes on to shut the look');
    await debug(pill, { debug: 'key', name: 'cancel' });
    const shut = await snapshot(pill);
    assert.ok(!shut.menu.open && shut.card && shut.typing_field, 'Esc shuts the look, the card stays and the typing line is back');
    assert.equal(await isKey(false), true, 'the keys go back to the front app');
    assert.deepEqual(await keys(), [false, false]);
    assert.equal(outputLines(pill).slice(sent).filter((l) => l.action).length, 0, 'nothing was sent to the voice');

    // The typing line was in use: the press that starts the hold is a click off the typing line, so it gives the
    // keys up; once the look is shut they are with the front app, and a click on the typing line takes them again.
    await click(pill, { x: rest.card[0] + W / 2, y: corner(rest).cap.y + 54 });
    assert.equal(await isKey(true), true, 'a click on the typing line takes the keys');
    await openMenu(pill, corner(rest).barPt);
    await debug(pill, { debug: 'key', name: 'cancel' });
    await sleep(300);
    assert.deepEqual([(await snapshot(pill)).menu.open, ...await keys()], [false, false, false], 'the look is shut and the keys are with the front app');
    await click(pill, { x: rest.card[0] + W / 2, y: corner(rest).cap.y + 54 });
    assert.equal(await isKey(true), true, 'a click on the typing line takes the keys again');
    assert.equal(front(), frontBefore, 'the front app never changed');
  });
});

test('the upload picker sends a path and cancel sends nothing', { timeout: 180_000 }, async () => {
  const dir = mkdtempSync(join(tmpdir(), 'leko-footer-upload-'));
  const good = join(dir, 'sites.txt');
  writeFileSync(good, 'example.com\n');
  const bad = join(dir, 'sites.pdf');
  writeFileSync(bad, 'x');
  try {
    for (const [what, chosen, expected] of [['a .txt file', good, good], ['a file that is not .txt or .csv', bad, null], ['cancel', '', null]]) {
      await withEnvPill({ LEKO_PILL_TEST_OPEN_PATH: chosen }, async (pill) => {
        await place(pill, 'bottom');
        const s = await ask(pill, UPLOAD);
        assert.equal(s.footer.options, 1, 'one upload option');
        const CHIP = 60; // the single "Upload a list" chip spans about x 12 to 122
        await click(pill, cell(s, CHIP));
        await sleep(500);
        const sent = outputLines(pill).filter((l) => l.action === 'footer_file');
        if (expected) assert.deepEqual(sent, [{ action: 'footer_file', node: NODE, id: 'list', path: expected }], `${what} sends one footer_file line with its path`);
        else assert.deepEqual(sent, [], `${what} sends nothing`);
        if (!expected) {
          await click(pill, cell(s, CHIP));
          await sleep(300);
          assert.equal(outputLines(pill).filter((l) => l.action === 'footer_file').length, 0, `${what}: the question can still be answered later`);
        }
      });
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
  console.log('the upload picker sends a path and cancel sends nothing: ok');
});

test('the pill stays on its pixel when the footer appears', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    // While the bar is open the pill is not drawn (anchor.capsule is null); its spot is the slot.
    const where = (s) => JSON.stringify([s.slot, s.capsule]);
    const drawn = (s) => JSON.stringify(s.anchor.capsule?.model ?? null);
    const rest = await snapshot(pill);
    const plain = await ask(pill, null);
    const withFooter = await ask(pill, null).then(async () => { await closeCard(pill); return ask(pill, FOUR); });
    assert.equal(where(plain), where(rest), 'a card with no footer leaves the pill where it was');
    assert.equal(where(withFooter), where(rest), 'the footer appearing leaves the pill on its pixel');
    assert.equal(withFooter.card[3], plain.card[3] + 34, 'the card grew by exactly the chip row (CHIPS_H = 34 in ui/src/native/footer/layout.rs; the message bar is there with or without options)');
    await click(pill, cell(withFooter, BACK));
    await click(pill, cell(withFooter, W / 2));
    assert.equal((await snapshot(pill)).typing_field, true, 'the typing line is open for the type option');
    assert.equal(where(await snapshot(pill)), where(rest), 'the morph leaves the pill on its pixel');
    assert.equal(drawn(withFooter), 'null', 'the pill is not drawn while the bar is open');
    // Escape shuts the bar; once it has shrunk the pill is drawn again on the very same pixel.
    await debug(pill, { debug: 'footer_key', code: 53 });
    await sleep(1500);
    const shut = await snapshot(pill);
    assert.equal(shut.card, null, 'Escape shuts the bar');
    assert.notEqual(drawn(rest), 'null', 'at rest the pill is drawn');
    assert.equal([where(shut), drawn(shut)].join(), [where(rest), drawn(rest)].join(), 'the pill is back on its pixel after the bar shut');
    console.log('the pill stays on its pixel when the footer appears: ok');
  });
});

test('the footer adds no idle cpu timers or memory growth', { timeout: 420_000 }, async () => {
  for (const file of readdirSync(join(ROOT, 'ui/src/native/footer')).filter((f) => f.endsWith('.rs'))) {
    assert.doesNotMatch(readFileSync(join(ROOT, 'ui/src/native/footer', file), 'utf8'), /NSTimer|CVDisplayLink|dispatch_after|thread::spawn|sleep\(|afterDelay|performSelector/, `${file} adds no timer, display link or loop`);
  }
  // The card normally closes after 30 s idle; hold it open so the whole window measures an open card.
  await withEnvPill({ LEKO_PILL_IDLE_MS: '600000' }, async (pill) => {
    await place(pill, 'bottom');
    const pid = pill.child.pid;
    const idle = footprintBytes(pid);
    assert.ok(idle <= 12 * MB, `idle footprint ${(idle / MB).toFixed(2)} MB must be at most 12 MB`);
    const s = await ask(pill, FOUR);
    assert.equal(s.footer.options, 4);
    const wake = async (what) => {
      await sleep(1500); const a = (await snapshot(pill)).next_wake; await sleep(400);
      assert.equal((await snapshot(pill)).next_wake, a, `${what}: no timer keeps re-arming`);
    };
    await wake('with a 4-option footer showing');
    await sleep(2000);
    let used = null; // A window counts only when no real key or pointer input came in it.
    for (let k = 0; k < 8 && used === null; k += 1) { const before = cpuMs(pid); await sleep(30_000); if (inputIdleS() >= 30) used = cpuMs(pid) - before; }
    assert.notEqual(used, null, 'the real keyboard and pointer stayed still for one 30 s window');
    assert.equal((await snapshot(pill)).footer.options, 4, 'the footer stayed on screen');
    assert.ok(used <= 30, `${used} ms of CPU in 30 s with a footer showing, at most 30`);
    await closeCard(pill);
    for (let n = 0; n < 30; n += 1) {
      await ask(pill, FOUR, { query: `Question ${n}?` });
      await closeCard(pill);
    }
    await sleep(3000);
    const after = footprintBytes(pid);
    assert.ok(after <= 14 * MB, `footprint after 30 open-close cycles ${(after / MB).toFixed(2)} MB must be at most 14 MB`);
    console.log(`the footer adds no idle cpu timers or memory growth: ok (cpu ${used} ms in 30 s, footprint ${(idle / MB).toFixed(2)} then ${(after / MB).toFixed(2)} MB)`);
  });
});
