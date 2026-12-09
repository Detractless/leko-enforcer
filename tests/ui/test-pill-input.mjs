import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const PILL = resolve(ROOT, 'target/release/leko-pill');

function probe(points) {
  const input = points.map((point) => JSON.stringify(point)).join('\n') + '\n';
  const result = spawnSync(PILL, ['--input-probe'], { input, encoding: 'utf8' });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim().split('\n').filter(Boolean).map((line) => JSON.parse(line));
}

const inside = { x: 150, y: 120 };
const outside = { x: 500, y: 500 };

test('cursor_poll_uses_an_injectable_provider', () => {
  const source = readFileSync(resolve(ROOT, 'ui/src/native_input.rs'), 'utf8');
  assert.match(source, /trait CursorProvider/);
  assert.match(source, /struct TestCursor/);
  assert.match(source, /NSEvent::mouseLocation/);
  const [first] = probe([inside]);
  assert.equal(first.inside, true);
});

test('cursor_inside_and_outside_emit_hover_transitions', () => {
  const states = probe([inside, inside, outside, outside, inside]);
  assert.deepEqual(states.map((item) => item.event), ['enter', 'none', 'leave', 'none', 'enter']);
});

test('poll_cadence_adapts_to_proximity', () => {
  const [near, far] = probe([inside, outside]);
  assert.equal(near.cadence_ms, 16);
  assert.equal(far.cadence_ms, 90);
  const source = readFileSync(resolve(ROOT, 'ui/src/native_input.rs'), 'utf8');
  assert.match(source, /if near \{ 16 \} else \{ 90 \}/);
});

test('click_through_flips_only_while_inside', () => {
  const [near, far] = probe([inside, outside]);
  assert.equal(near.ignore_mouse, false);
  assert.equal(far.ignore_mouse, true);
  const source = readFileSync(resolve(ROOT, 'ui/src/native_input.rs'), 'utf8');
  assert.match(source, /setIgnoresMouseEvents/);
});

test('window_calls_stay_on_main_thread', () => {
  const main = readFileSync(resolve(ROOT, 'ui/src/main.rs'), 'utf8');
  const loopAt = main.indexOf('event_loop.run(');
  assert.ok(loopAt > 0);
  assert.match(main.slice(loopAt), /set_ignores_mouse/, 'NSWindow mutation must happen inside the event loop');
  assert.match(main, /Message::PollTick/);
  assert.doesNotMatch(main, /thread::spawn\(move \|\| \{[\s\S]{0,400}set_ignores_mouse/);
});

test('first_mouse_down_is_accepted_without_activation', () => {
  const native = readFileSync(resolve(ROOT, 'ui/src/native_input.rs'), 'utf8');
  assert.match(native, /LekoNonActivatingPanel/);
  assert.match(native, /canBecomeKeyWindow/);
  assert.doesNotMatch(native, /NSWindow::class\(\)\.instance_method/);
  const main = readFileSync(resolve(ROOT, 'ui/src/main.rs'), 'utf8');
  assert.match(main, /with_accept_first_mouse\(true\)/);
  assert.match(main, /set_ignores_mouse/);
  assert.doesNotMatch(main, /160\.0 \/ scale/);
  const js = readFileSync(resolve(ROOT, 'ui/src/web/pill.js'), 'utf8');
  assert.match(js, /pointerdown/);
});

test('interaction_never_steals_keyboard_focus', () => {
  const native = readFileSync(resolve(ROOT, 'ui/src/native_input.rs'), 'utf8');
  assert.match(native, /styleMask: 128usize/);
  assert.match(native, /canBecomeMainWindow/);
  const main = readFileSync(resolve(ROOT, 'ui/src/main.rs'), 'utf8');
  assert.match(main, /ActivationPolicy::Accessory/);
  assert.match(main, /set_activate_ignoring_other_apps\(false\)/);
  assert.match(main, /focused\(false\)/);
});

test('hold_and_click_still_emit_the_same_actions', () => {
  const js = readFileSync(resolve(ROOT, 'ui/src/web/pill.js'), 'utf8');
  assert.match(js, /pointerup/);
  assert.match(js, /heldFor <= 200/);
  assert.match(js, /post\('ptt_start'\)/);
  // A hold of 200 ms or less is a click: it posts ptt_cancel; a longer hold posts ptt_end.
  assert.match(js, /post\(heldFor <= 200 \? 'ptt_cancel' : 'ptt_end'\)/);
  const voice = readFileSync(resolve(ROOT, 'voice_rs/src/main.rs'), 'utf8');
  assert.match(voice, /"ptt_cancel"( \| "stop")? =>/);
  assert.match(voice, /"ptt_end" =>/);
});

test('platform_hooks_keep_non_macos_builds_safe', () => {
  const source = readFileSync(resolve(ROOT, 'ui/src/native_input.rs'), 'utf8');
  assert.match(source, /#\[cfg\(not\(target_os = "macos"\)\)\]/);
  assert.match(source, /fn set_ignores_mouse/);
});

test('headless_input_tests_are_deterministic', () => {
  const main = readFileSync(resolve(ROOT, 'ui/src/main.rs'), 'utf8');
  assert.match(main, /--input-probe/);
  assert.match(main, /--headless/);
  assert.doesNotMatch(main, /AVAudio|microphone/);
  const a = probe([inside, outside]);
  const b = probe([inside, outside]);
  assert.deepEqual(a, b);
});

test('release_binary_and_full_commands_are_verified_externally', () => {
  assert.ok(PILL);
  const result = spawnSync(PILL, ['--headless'], {
    input: JSON.stringify({ event: 'idle', now_ms: 0, duration_ms: 0 }) + '\n',
    encoding: 'utf8',
  });
  assert.equal(result.status, 0, result.stderr);
  assert.equal(JSON.parse(result.stdout.trim()).state, 'idle');
});

test('idle_hover_never_resizes_window_and_blocked_takes_priority', () => {
  const events = [
    { event: 'hover_on', now_ms: 0 },
    { event: 'hover_off', now_ms: 50 },
    { event: 'reply_card', now_ms: 100, text: 'Rules active', columns: ['Rule', 'State'], rows: [['Demo', 'Blocked']] },
    { event: 'blocked', now_ms: 200 },
  ];
  const result = spawnSync(PILL, ['--headless'], {
    input: events.map((e) => JSON.stringify(e)).join('\n') + '\n',
    encoding: 'utf8',
  });
  assert.equal(result.status, 0, result.stderr);
  const [idleHoverOn, idleHoverOff, cardOpen, blocked] = result.stdout
    .trim()
    .split('\n')
    .filter(Boolean)
    .map((line) => JSON.parse(line));
  assert.equal(idleHoverOn.card_active, false);
  assert.equal(idleHoverOn.card_width, 160);
  assert.equal(idleHoverOn.card_height, 120);
  assert.equal(idleHoverOff.card_height, idleHoverOn.card_height);
  assert.equal(idleHoverOff.card_width, 160);
  assert.equal(cardOpen.card_active, true);
  assert.equal(blocked.state, 'blocked');
  assert.equal(blocked.text, 'Blocked');
  assert.equal(blocked.card_active, false);
  assert.equal(blocked.card_width, 160);
  assert.equal(blocked.card_height, 120);
});
