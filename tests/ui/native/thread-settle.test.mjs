// Settled card turns and outcome icons on a live debug pill, plus source checks that the term
// popup code is gone and the thread folders stay within their caps.
import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { ROOT, debug, place, sleep, state, withDebugPill } from './pill-probe.mjs';
import { showCard } from './rule-card-probe.mjs';

const bubbles = async (pill) => (await debug(pill, { debug: 'bubbles' })).bubbles;

async function say(pill, query, extra) {
  pill.send(state('thinking', { query }));
  pill.send({ type: 'reply_card', text: `Answer to ${query}`, query, duration_ms: 200, ...extra });
  await sleep(900);
  pill.send(state('idle'));
  await sleep(600);
}

test('a_live_card_turn_draws_only_its_card', { timeout: 120_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    const form = { rule_form: { stage: 'step', done: [{ field: 'schedule', label: 'Schedule', value: 'Pomodoro Schedule' }] } };
    await showCard(pill, 'Choose a target for this rule.', { ...form, settle: { icon: 'edit', text: 'Started a rule.' } });
    const live = (await bubbles(pill)).filter((d) => d.live);
    assert.ok(live.length >= 1, 'the live turn draws');
    assert.ok(live.every((d) => d.card === true), 'every live entry is a card');
    assert.ok(!live.some((d) => d.text === 'Started a rule.'), 'no settle bubble beside the live card');
  });
});

test('outcome_replies_start_with_their_icon', { timeout: 180_000 }, async () => {
  await withDebugPill(async (pill) => {
    await place(pill, 'bottom');
    for (const icon of ['check', 'trash', 'plus', 'x']) {
      await say(pill, `do ${icon}`, { outcome: { icon, text: `Did ${icon}.` } });
      const live = (await bubbles(pill)).filter((d) => d.live && !d.card).at(-1);
      assert.equal(live?.icon, icon, `${icon}: the live reply starts with its icon`);
      assert.equal(live?.bubble, true, `${icon}: the icon sits in a bubble`);
    }
    await say(pill, 'and then', {});
    const all = await bubbles(pill);
    assert.deepEqual(all.filter((d) => !d.live && d.icon).map((d) => d.icon), ['check', 'trash', 'plus', 'x'], 'archived replies keep their icons');
    assert.equal(all.filter((d) => d.live && !d.card).at(-1)?.icon ?? null, null, 'the new live reply has no icon');
  });
});

const src = join(ROOT, 'ui/src/native');
const rs = (dir) => readdirSync(dir).filter((f) => f.endsWith('.rs'));
const lines = (file) => readFileSync(file, 'utf8').split('\n').length - (readFileSync(file, 'utf8').endsWith('\n') ? 1 : 0);

function walk(dir, out = []) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, e.name);
    if (e.isDirectory()) walk(p, out);
    else if (e.name.endsWith('.rs')) out.push(p);
  }
  return out;
}

test('tooltip_code_is_gone_and_thread_folders_stay_in_caps', () => {
  assert.equal(existsSync(join(src, 'term_hints/tooltip.rs')), false, 'tooltip.rs is deleted');
  for (const f of walk(src)) {
    const text = readFileSync(f, 'utf8');
    assert.ok(!/tooltip_root|show_note|\bTooltip\b/.test(text), `${f} has no term panel code`);
  }
  for (const dir of ['term_hints', 'thread']) {
    const files = rs(join(src, dir));
    assert.ok(files.length <= 8, `${dir}/ has ${files.length} files`);
    for (const f of files) assert.ok(lines(join(src, dir, f)) <= 349, `${dir}/${f} is at most 349 lines`);
  }
  const flow = join(src, 'card_flow.rs');
  const before = execFileSync('git', ['show', 'HEAD:ui/src/native/card_flow.rs'], { cwd: ROOT, encoding: 'utf8' }).split('\n').length - 1;
  assert.ok(lines(flow) <= Math.min(before, 349), 'card_flow.rs gains no lines');
});
