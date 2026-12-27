// What a thread costs: memory, timers, processes, and the pill's own place on screen.
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { actionsFrom, children, click, corner, debug, footprintBytes, openFiles, openMenu, place, reply, sleep, snapshot, startPill, state, waitFor, withDebugPill } from '../pill-probe.mjs';

const MB = 1024 * 1024;
const answer = (n) => `Answer ${n}: here is the plan for the day, in plain words. Start with the first task, keep the second for after lunch, and leave the rest for tomorrow so nothing is rushed.`;
/** CPU time of a process in milliseconds, from ps (10 ms steps). */
function cpuMs(pid) {
  const text = spawnSync('ps', ['-o', 'time=', '-p', String(pid)], { encoding: 'utf8' }).stdout.trim();
  const [m, s] = text.split(':');
  return Math.round((Number(m) * 60 + Number(s)) * 1000);
}
const stopPill = async (pill) => { pill.close(); await Promise.race([pill.exited, sleep(3000)]); pill.kill(); };

test('memory stays at or under 12 MB idle and 14 MB after thirty full threads', { timeout: 420_000 }, async () => {
  const pill = startPill();
  try {
    assert.ok(await waitFor(() => pill.output().includes('"check"'), 5000), `the pill started: ${pill.errors()}`);
    await sleep(8000);
    const pid = pill.child.pid;
    const idle = footprintBytes(pid);
    assert.ok(idle <= 12 * MB, `idle footprint ${(idle / MB).toFixed(2)} MB must be at most 12 MB`);
    assert.deepEqual(children(pid), [], 'no child process at rest');
    for (let thread = 0; thread < 30; thread += 1) {
      for (let turn = 1; turn <= 12; turn += 1) {
        const query = `Thread ${thread} question ${turn}?`;
        pill.send(state('thinking', { query }));
        pill.send(state('speaking', { duration_ms: 60 }));
        pill.send({ type: 'reply_card', text: answer(turn), query, duration_ms: 60 });
        await sleep(110);
        pill.send(state('idle'));
        await sleep(20);
      }
      if (thread === 14) assert.deepEqual(children(pid), [], 'no helper process in the middle of the run');
      pill.send({ type: 'card_dismiss' });
      await sleep(350);
    }
    await sleep(3000);
    const after = footprintBytes(pid);
    assert.ok(after <= 14 * MB, `footprint after 30 threads of 12 turns ${(after / MB).toFixed(2)} MB must be at most 14 MB`);
    assert.deepEqual(children(pid), [], 'no child process after the run');
    assert.doesNotMatch(openFiles(pid), /WebKit\.framework/, 'WebKit is never loaded');
    console.log(`# footprint idle ${(idle / MB).toFixed(2)} MB, after 30 threads ${(after / MB).toFixed(2)} MB`);
  } finally {
    await stopPill(pill);
  }
});

test('a closed thread leaves no timer behind and the resting pill stays quiet', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const rest = await snapshot(pill);
    assert.equal(rest.outside_monitor, false, 'no outside watcher before any card');
    assert.equal(rest.next_wake, null, 'no timer before any card');
    const open = await reply(pill, answer(1), 'Question?');
    assert.equal(open.outside_monitor, false, 'an open card with no list open has no outside watcher');
    await click(pill, corner(open).modelPt);
    await sleep(400);
    const menu = await snapshot(pill);
    assert.deepEqual([menu.menu.open, menu.outside_monitor], [true, true], 'the watcher is there while the small model list is open');
    await debug(pill, { debug: 'key', name: 'cancel' });
    await sleep(200);
    const menuClosed = await snapshot(pill);
    assert.deepEqual([menuClosed.menu.open, menuClosed.outside_monitor], [false, false], 'closing the menu keeps the card and removes the watcher');
    await debug(pill, { debug: 'key', name: 'cancel' });
    await sleep(1500);
    const closed = await snapshot(pill);
    assert.equal(closed.card, null, 'the card is closed');
    assert.equal(closed.outside_monitor, false, 'no outside watcher after the card closes');
    assert.equal(closed.next_wake, null, 'no timer is left to run');
    // The glide and the menu leave nothing running either. An outside click only folds the menu.
    await reply(pill, answer(2), 'Again?');
    await click(pill, corner(await snapshot(pill)).modelPt);
    await sleep(400);
    await debug(pill, { debug: 'outside' });
    await sleep(200);
    const folded = await snapshot(pill);
    assert.deepEqual([folded.menu.open, folded.outside_monitor], [false, false], 'the first outside click only closes the menu, and the watcher goes with it');
    const second = await debug(pill, { debug: 'outside' });
    await sleep(300);
    assert.equal(second.heard, false, 'a second outside click is not even heard');
    assert.ok((await snapshot(pill)).card, 'and the card stays open');
    await debug(pill, { debug: 'key', name: 'cancel' });
    await sleep(1500);
    const again = await snapshot(pill);
    assert.deepEqual([again.card, again.menu.open, again.outside_monitor, again.next_wake], [null, false, false, null], 'Esc ends everything');
    const pid = pill.child.pid;
    await sleep(2000);
    const before = cpuMs(pid);
    await sleep(30_000);
    const used = cpuMs(pid) - before;
    assert.ok(used <= 30, `${used} ms of CPU in 30 s at rest, at most 30`);
    console.log(`# cpu at rest: ${used} ms in 30 s`);
    assert.deepEqual(actionsFrom(pill).filter((a) => a === 'stop'), [], 'nothing was stopped on the way');
  });
});

test('the pill stays on its exact spot while the thread and menu change the card', { timeout: 240_000 }, async () => {
  for (const where of ['bottom', 'top']) {
    await withDebugPill(async (pill) => {
      await place(pill, where);
      const start = await snapshot(pill);
      // The pill grows and shrinks around its center with its look, so its center is its place.
      const centre = (r) => [r[0] + r[2] / 2, r[1] + r[3] / 2];
      // While the bar is open the pill is not drawn (anchor.capsule is null), so its spot is the slot.
      const spot = (s) => JSON.stringify([s.slot, centre(s.capsule)]);
      const drawnAt = (s) => (s.anchor.capsule ? centre(s.anchor.capsule.live) : null);
      assert.notEqual(drawnAt(start), null, `${where}: the resting pill is drawn`);
      const home = spot(start);
      const check = async (what, s = null) => {
        const now = s || await snapshot(pill);
        assert.equal(spot(now), home, `${where}: the pill did not move ${what}`);
        return now;
      };
      let last;
      for (let turn = 1; turn <= 13; turn += 1) {
        last = await reply(pill, `${answer(turn)} ${answer(turn + 40)} ${answer(turn + 80)}`, `Question ${turn}?`, { settle: 250 });
        await check(`while turn ${turn} grew the thread`, last);
        if (turn === 5) {
          await openMenu(pill, corner(last).barPt);
          const opened = await check('with the menu open');
          assert.equal(opened.menu.open, true);
          // The Settings page is 75 pt taller than the closed bar, so its top row moved up. A click on its back arrow shuts it.
          await click(pill, corner(opened, 'settings').backPt);
          await sleep(150);
          assert.equal((await check('after the menu closed')).menu.open, false);
        }
      }
      assert.equal(last.turns, 12, `${where}: the 13th turn dropped the oldest`);
      for (const dy of [-400, 700, -150]) { await debug(pill, { debug: 'scroll', dy }); await sleep(120); await check(`after scrolling by ${dy}`); }
      await openMenu(pill, corner(await snapshot(pill)).barPt);
      await check('with the menu open on a full thread');
      await debug(pill, { debug: 'key', name: 'cancel' });
      await debug(pill, { debug: 'key', name: 'cancel' });
      await sleep(1000);
      const closed = await check('after the card closed');
      assert.equal(closed.card, null, `${where}: the card is closed`);
      assert.deepEqual(drawnAt(closed), drawnAt(start), `${where}: the pill is drawn again on its first spot`);
    });
  }
});
