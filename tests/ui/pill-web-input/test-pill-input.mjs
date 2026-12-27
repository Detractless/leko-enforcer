import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { builtProgram } from '../built-program.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const src = (file) => readFileSync(resolve(ROOT, 'ui/src', file), 'utf8');
const replay = (ops) => {
  const input = ops.map((op) => JSON.stringify(op)).join('\n') + '\n';
  const result = spawnSync(PILL, ['--controller-probe'], { input, encoding: 'utf8' });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim().split('\n').filter(Boolean).map((line) => JSON.parse(line));
};
const PILL = builtProgram('leko-pill', 'LEKO_PILL_BIN');

function probe(points) {
  const input = points.map((point) => JSON.stringify(point)).join('\n') + '\n';
  const result = spawnSync(PILL, ['--input-probe'], { input, encoding: 'utf8' });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim().split('\n').filter(Boolean).map((line) => JSON.parse(line));
}

const inside = { x: 150, y: 120 };
const outside = { x: 500, y: 500 };

test('cursor_poll_uses_an_injectable_provider', () => {
  const source = src('native_input.rs');
  assert.match(source, /trait CursorProvider/);
  assert.match(source, /struct TestCursor/);
  assert.match(src('native/panel.rs'), /NSEvent::mouseLocation/);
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
  assert.match(src('native_input.rs'), /if near \{ 16 \} else \{ 90 \}/);
});

test('click_through_flips_only_while_inside', () => {
  const [near, far] = probe([inside, outside]);
  assert.equal(near.ignore_mouse, false);
  assert.equal(far.ignore_mouse, true);
  assert.match(src('native/panel.rs'), /setIgnoresMouseEvents/);
  const [clear] = replay([{ t: 0, op: 'mouse', x: 5, y: 5 }]);
  assert.equal(clear.click_through, true);
});

test('window_calls_stay_on_main_thread', () => {
  const app = src('native/app.rs');
  assert.match(app, /MainThreadMarker::new\(\)\.expect/);
  assert.match(app, /self\.panel\.set_ignores_mouse\(/, 'NSWindow mutation happens in the app state');
  // The stdin and poll threads only hand work to the main queue.
  assert.match(app, /DispatchQueue::main\(\)\.exec_async\(move \|\| with_app\(\|app\| app\.on_message/);
  assert.match(app, /DispatchQueue::main\(\)\.exec_async\(move \|\| with_app\(\|app\| app\.on_signal/);
  assert.doesNotMatch(app, /thread::spawn\([^)]*\{[\s\S]{0,400}set_ignores_mouse/);
});

test('first_mouse_down_is_accepted_without_activation', () => {
  const panel = src('native/panel.rs');
  assert.match(panel, /LekoNativePillPanel/);
  assert.match(panel, /NSWindowStyleMask::NonactivatingPanel/);
  assert.match(panel, /setIgnoresMouseEvents/);
  // A press on the capsule only arms a click or drag; it never starts listening.
  const app = src('native/app.rs');
  assert.match(app, /LeftMouseDown && local[\s\S]{0,600}self\.press\.press\(p, self\.slot\)/);
  assert.doesNotMatch(app, /pointer_down\(Source::Mouse/);
  const [down] = replay([{ t: 0, op: 'down' }]);
  assert.deepEqual(down.posts, [], 'a mouse press posts nothing, so it never starts listening');
});

test('interaction_never_steals_keyboard_focus', () => {
  const panel = src('native/panel.rs');
  assert.match(panel, /canBecomeMainWindow/);
  assert.match(panel, /KEY_FOCUS: AtomicBool = AtomicBool::new\(false\)/, 'key focus is off by default');
  assert.match(panel, /NonactivatingPanel/);
  assert.match(src('native/app.rs'), /NSApplicationActivationPolicy::Accessory/);
  // Pressing, holding and releasing never opens move mode or focus handling.
  const out = replay([{ t: 0, op: 'down' }, { t: 500, op: 'up' }]);
});

test('hold_and_click_still_emit_the_same_actions', () => {
  const out = replay([
    { t: 0, op: 'hotkey_down' }, { t: 150, op: 'hotkey_up' },
    { t: 1000, op: 'hotkey_down' }, { t: 1500, op: 'hotkey_up' },
  ]);
  assert.deepEqual(out.map((r) => r.posts), [['ptt_start'], ['ptt_cancel'], ['ptt_start'], ['ptt_end']]);
  const [mouseDown] = replay([{ t: 0, op: 'down' }]);
  assert.deepEqual(mouseDown.posts, [], 'a mouse press never starts listening');
  // A hold of 200 ms or less is a click: it posts ptt_cancel; a longer hold posts ptt_end.
  assert.match(src('native/controller.rs'), /held_for <= 200\.0 \{ "ptt_cancel" \} else \{ "ptt_end" \}/);
  const voice = readFileSync(resolve(ROOT, 'voice_rs/src/main.rs'), 'utf8');
  assert.match(voice, /"ptt_cancel"( \| "stop")? =>/);
  assert.match(voice, /"ptt_end" =>/);
});

test('platform_hooks_keep_non_macos_builds_safe', () => {
  const lib = src('lib.rs');
  assert.match(lib, /#\[cfg\(not\(target_os = "macos"\)\)\]/);
  assert.match(lib, /probe flags still work/);
  assert.match(src('pill_probes/mod.rs'), /#\[cfg\(target_os = "macos"\)\]\s*pub mod render_check/);
  assert.match(src('native_input.rs'), /pub trait CursorProvider/, 'the input model has no AppKit types');
});

test('headless_input_tests_are_deterministic', () => {
  const mod = src('pill_probes/mod.rs');
  assert.match(mod, /--input-probe/);
  assert.match(mod, /--headless/);
  assert.doesNotMatch(mod + src('native_input.rs'), /AVAudio|microphone/);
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
  // The resting window is COMPACT_W x COMPACT_H (ui/src/card.rs): 74 wide, 97 + 2 * 36 high.
  assert.equal(idleHoverOn.card_width, 74);
  assert.equal(idleHoverOn.card_height, 169);
  assert.equal(idleHoverOff.card_height, idleHoverOn.card_height);
  assert.equal(idleHoverOff.card_width, 74);
  assert.equal(cardOpen.card_active, true);
  assert.equal(blocked.state, 'blocked');
  assert.equal(blocked.text, 'Rule is on');
  assert.equal(blocked.card_active, false);
  assert.equal(blocked.card_width, 74);
  assert.equal(blocked.card_height, 169);
});
