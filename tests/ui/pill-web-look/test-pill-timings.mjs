import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const PILL = process.env.LEKO_PILL_BIN || resolve(ROOT, 'target/release/leko-pill');
const src = (file) => readFileSync(resolve(ROOT, 'ui/src', file), 'utf8');

/** Replays controller ops on a virtual clock; returns the report after each op. */
export function replayOps(ops, args = []) {
  const input = ops.map((op) => JSON.stringify(op)).join('\n') + '\n';
  const result = spawnSync(PILL, ['--controller-probe', ...args], { input, encoding: 'utf8', timeout: 60_000 });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim().split('\n').filter(Boolean).map((line) => JSON.parse(line));
}

const msg = (t, message) => ({ t, op: 'msg', msg: message });
const card = (t, text) => msg(t, { type: 'reply_card', text });
const at = (t) => ({ t, op: 'query' });
const posts = (out) => out.flatMap((r) => r.posts);

test('word_timings_drive_word_reveal_and_pointerdown_dismisses_active_card', () => {
  const out = replayOps([
    card(1000, 'Alpha beta.'),
    msg(1000, { type: 'state', state: 'speaking', text: 'Alpha beta.', duration_ms: 2000, word_timings_ms: [160, 820] }),
    at(1100), at(1170),
    { t: 1200, op: 'down' }, { t: 1250, op: 'up' }, at(2500),
  ]);
  assert.equal(out[1].card.body, '', 'nothing shows before the first word time');
  assert.equal(out[2].card.body, '');
  assert.equal(out[3].card.body, 'Alpha ', 'the first word shows at its time, 160 ms in');
  assert.equal(out[4].card.active, true, 'a press keeps the open card: the thread goes on');
  assert.deepEqual(out[4].posts, ['hush', 'ptt_start'], 'the press hushes her and opens the mic');
  assert.equal(out[4].state, 'held');
  assert.deepEqual(out[5].posts.filter((a) => a !== 'card_dismiss'), ['ptt_cancel', 'thread_end'], 'a quick release stops and ends the thread');
  assert.ok(!posts(out).includes('ptt_end'), 'no turn starts from the quick press');
  assert.equal(out[5].state, 'stopped', 'stopped shows for 1.2 s after the release');
  assert.equal(out[6].state, 'idle');
  assert.equal(out[6].next_wake, null, 'nothing is left scheduled');
});

test('letter_reveal_mode_types_individual_characters_across_word_windows', () => {
  const times = [1050, 1105, 1205, 1305, 1405, 1570, 1740];
  const out = replayOps([
    card(1000, 'No go.'),
    msg(1000, { type: 'state', state: 'speaking', text: 'No go.', duration_ms: 900, word_timings_ms: [100, 400], reveal_mode: 'letter' }),
    ...times.map(at),
  ]);
  const steps = out.slice(2).map((r) => r.card.body);
  assert.equal(out[1].card.body, '');
  assert.deepEqual(steps.slice(0, 3), ['', 'N', 'No'], 'one character at a time inside the first word window');
  for (let i = 1; i < steps.length; i += 1) assert.ok(steps[i].startsWith(steps[i - 1]), `${steps[i - 1]} then ${steps[i]}`);
  assert.ok(steps.some((s) => s === 'No g' || s === 'No go'), `the second word types by character: ${steps}`);
  assert.equal(steps[steps.length - 1], 'No go.');
  assert.match(src('native/card_flow.rs'), /letter_mode = mode == Some\("letter"\)/);
});

test('a_hold_during_thinking_stops_her_listens_at_once_and_ignores_stale_messages', () => {
  const out = replayOps([
    msg(0, { type: 'state', state: 'thinking' }),
    { t: 100, op: 'down' },
    msg(200, { type: 'audio_level', level: 0.95 }), at(210),
    msg(300, { type: 'state', state: 'idle' }), msg(310, { type: 'state', state: 'speaking' }),
    at(1400), { t: 1500, op: 'up' },
  ]);
  assert.equal(out[0].visual, 'thinking');
  assert.deepEqual([out[1].state, out[1].posts, out[1].bars], ['held', ['stop', 'ptt_start'], 7], 'stop goes out first, then the new turn');
  assert.ok(out[3].bar_heights.some((h) => h > 2.5), 'the bars follow the mic during the hold');
  assert.equal(out[4].state, 'held', 'a stale idle is ignored');
  assert.equal(out[5].state, 'held', 'a stale speaking is ignored');
  assert.deepEqual([out[6].state, out[6].hold], ['held', true], 'still holding 1.3 s later');
  assert.deepEqual([out[7].state, out[7].posts], ['listening', ['ptt_end']], 'the release hands the new recording to the turn');
  assert.deepEqual(posts(out), ['stop', 'ptt_start', 'ptt_end']);
});

test('card_cursor_updates_close_button_and_card_hover_without_window_focus', () => {
  const out = replayOps([
    card(0, 'Hello'),
    { t: 10, op: 'card_hover', on: true }, { t: 20, op: 'card_hover', on: true },
    { t: 30, op: 'card_hover', on: false },
  ]);
  assert.deepEqual(out.map((r) => r.posts), [[], ['card_hover_on'], [], ['card_hover_off']], 'one post per hover change');
  assert.equal(out[1].card.hovered, true);
  assert.equal(out[3].card.hovered, false);
  // The app hit-tests the capsule halves from the global cursor, so the panel never needs focus.
  const app = src('native/app.rs');
  assert.match(app, /self\.ctrl\.thread\.menu\.hot = match hit \{ CardHit::Menu => Hot::Menu, CardHit::Close => Hot::Close/);
  assert.match(app, /self\.ctrl\.set_card_hover\(hit != CardHit::Outside, now\)/);
  assert.match(src('native/panel.rs'), /KEY_FOCUS: AtomicBool = AtomicBool::new\(false\)/);
  assert.match(src('native/thread/corner_capsule.rs'), /Hot::Close/);
});

test('card_close_click_stops_active_speaking_but_only_dismisses_when_idle', () => {
  const speaking = replayOps([
    card(0, 'Alpha beta.'),
    msg(0, { type: 'state', state: 'speaking', text: 'Alpha beta.', duration_ms: 1500, word_timings_ms: [100, 600] }),
    { t: 100, op: 'close' }, at(1400),
  ]);
  assert.equal(speaking[2].card.active, false);
  assert.deepEqual(speaking[2].posts, ['card_dismiss', 'stop', 'thread_end']);
  assert.equal(speaking[2].state, 'stopped');
  assert.equal(speaking[3].state, 'idle', 'the stopped flash ends after 1.2 s');

  const quiet = replayOps([card(0, 'Quiet note.'), { t: 100, op: 'close' }]);
  assert.equal(quiet[1].card.active, false);
  assert.deepEqual(quiet[1].posts, ['card_dismiss', 'thread_end']);
  assert.equal(quiet[1].state, 'idle');
});

test('yellow_transcript_preview_and_simultaneous_reveal_flow', () => {
  // No native equivalent of the yellow preview. The closest native flow: a thinking message with a
  // query opens the card at once with the query bubble and "Thinking..." as body, and X stops speech.
  const out = replayOps([
    { t: 0, op: 'down' }, { t: 350, op: 'up' },
    msg(400, { type: 'state', state: 'thinking', query: 'Pause youtube' }),
    { t: 500, op: 'close' },
  ]);
  assert.equal(out[1].state, 'listening');
  assert.equal(out[1].card.active, false, 'no card while listening');
  assert.equal(out[2].state, 'thinking');
  assert.deepEqual([out[2].card.active, out[2].card.query, out[2].card.body], [true, 'Pause youtube', 'Thinking...']);
  assert.deepEqual(out[3].posts, ['card_dismiss', 'stop', 'thread_end']);
  assert.deepEqual([out[3].card.active, out[3].state], [false, 'stopped']);
  assert.match(src('native/card_layers.rs'), /think_pulse/, 'the thinking card text pulses');
});

test('right_click_does_not_start_or_interrupt_voice', () => {
  const out = replayOps([
    { t: 0, op: 'right_click' }, { t: 10, op: 'right_click' },
    msg(20, { state: 'speaking' }), { t: 30, op: 'right_click' },
  ]);
  assert.deepEqual(out[0].posts, ['move_toggle']);
  assert.ok(!posts(out).some((a) => a.startsWith('ptt_') || a === 'stop'), 'right click never talks or stops');
  assert.equal(out[3].posts.length, 0, 'ignored while the pill speaks');
  assert.equal(out[3].state, 'speaking');
  assert.equal(out[3].move_mode, false);
});

test('move_mode_drag_does_not_trigger_voice', () => {
  const out = replayOps([
    { t: 0, op: 'right_click' }, { t: 10, op: 'down' }, { t: 20, op: 'up' }, { t: 30, op: 'right_click' },
  ]);
  assert.deepEqual(posts(out), ['move_toggle', 'move_start', 'move_end', 'move_toggle']);
});

test('right_release_preserves_held_voice', () => {
  const out = replayOps([{ t: 0, op: 'down' }, { t: 100, op: 'right_click' }, { t: 200, op: 'up' }]);
  assert.deepEqual(out[0].posts, ['ptt_start']);
  assert.deepEqual([out[1].state, out[1].posts, out[1].move_mode], ['held', [], false], 'a right click does not end the hold');
  assert.deepEqual(out[2].posts, ['ptt_cancel']);
  const app = src('native/app.rs');
  assert.doesNotMatch(app, /RightMouseUp/, 'the right button release is not routed at all');
  assert.match(app, /RightMouseDown && local && inside\(self\.slot, p\)/);
});

test('move_mode_opens_during_quiet_timer', () => {
  const out = replayOps([
    msg(0, { state: 'timer_start', timer: '01:00' }), { t: 10, op: 'right_click' },
  ], ['--quiet-timer']);
  assert.equal(out[0].state, 'timer');
  assert.deepEqual([out[1].move_mode, out[1].posts], [true, ['move_toggle']]);
});

test('keyboard_move_routes_arrows_and_cancel_without_voice', () => {
  const out = replayOps([
    { t: 0, op: 'keyboard_move' }, { t: 10, op: 'key', key: 'left' }, { t: 20, op: 'key', key: 'cancel' },
  ]);
  assert.deepEqual(posts(out), ['move_keyboard_start', 'move_key_left', 'move_key_cancel']);
  assert.deepEqual(out[0].slot.slice(0, 2), out[2].slot.slice(0, 2), 'cancel puts the pill back where it began');
  assert.equal(out[2].move_mode, false);
});

// native-pill-flush-footer AC-014: the pill rests the moment speech ends, while the card stays open.
test('spoken_pill_rests_when_speech_ends_and_card_stays_open', () => {
  const out = replayOps([
    card(0, 'Hello there.'), msg(10, { state: 'speaking' }), msg(500, { state: 'idle' }),
    at(30_000), at(30_600), at(30_900),
  ]);
  assert.deepEqual([out[2].size, out[2].bars, out[2].card.active], [[54, 16], 0, true], 'the pill rests after speech while the card stays');
  assert.equal(out[3].card.active, true, 'and the card stays open for 30 s');
  assert.deepEqual([out[4].card.active, out[4].card.fading, out[4].size], [false, true, [54, 16]], 'then the card fades and the pill is idle');
  assert.equal(out[5].card.visible, false, 'the card is gone 300 ms later');
});

test('spoken_pill_shrinks_when_reply_card_is_closed_manually', () => {
  const out = replayOps([
    card(0, 'Hello there.'), msg(10, { state: 'speaking' }), msg(500, { state: 'idle' }),
    { t: 600, op: 'close' }, at(950),
  ]);
  assert.deepEqual([out[3].card.fading, out[3].size, out[3].state], [true, [54, 16], 'idle']);
  assert.ok(!out[3].posts.includes('stop'), 'closing after the speech stops nothing');
  assert.equal(out[4].card.visible, false);
});

test('new_reply_cancels_pending_card_close', () => {
  const out = replayOps([
    card(0, 'Hello there.'), msg(10, { state: 'speaking' }), msg(500, { state: 'idle' }),
    { t: 600, op: 'close' }, card(700, 'Next reply'), at(1300),
  ]);
  assert.equal(out[3].card.fading, true);
  assert.deepEqual([out[4].card.fading, out[4].card.active], [false, true], 'a new reply ends the fade');
  assert.deepEqual([out[5].card.visible, out[5].card.body], [true, 'Next reply'], 'and the old close timer never hides it');
});
