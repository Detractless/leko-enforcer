import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { msg, replay, state as st } from '../native/pill-probe.mjs';
import { builtProgram } from '../built-program.mjs';
const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const PILL = builtProgram('leko-pill', 'LEKO_PILL_BIN');
const src = (file) => readFileSync(resolve(ROOT, 'ui/src', file), 'utf8');
const gray = (name, rest) => new RegExp(`${name}: ${rest},`);
function headless(events, extraArgs = []) {
  const input = events.map((event) => JSON.stringify(event)).join('\n') + '\n';
  const result = spawnSync(PILL, ['--headless', ...extraArgs], { input, encoding: 'utf8' });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim().split('\n').filter(Boolean).map((line) => JSON.parse(line));
}

function timerProbe(queries) {
  const input = queries.map((q) => JSON.stringify(q)).join('\n') + '\n';
  const result = spawnSync(PILL, ['--timer-probe'], { input, encoding: 'utf8' });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim().split('\n').filter(Boolean).map((line) => JSON.parse(line));
}

test('one_unified_pill_replaces_the_circle_ui', () => {
  assert.equal(existsSync(resolve(ROOT, 'ui/web')), false);
  assert.equal(existsSync(resolve(ROOT, 'ui/src')), true);
  assert.equal(existsSync(resolve(ROOT, 'ui/pill')), false);
  assert.equal(existsSync(resolve(ROOT, 'ui/src/web')), false, 'the WebView pill is gone');
  assert.ok(existsSync(resolve(ROOT, 'ui/src/native/app.rs')), 'the native AppKit pill is the one pill');
});
test('idle_pill_is_a_fifty_five_by_fifty_five_box', () => {
  const [idle] = headless([{ event: 'idle', now_ms: 0, duration_ms: 0 }]);
  assert.equal(idle.state, 'idle');
  assert.equal(idle.text, '');
  assert.equal(idle.width, 55);
  assert.equal(idle.height, 55);
  assert.equal(idle.dash, false);
  assert.equal(idle.bars, 0);
});

test('blocked_flash_keeps_the_pill_size', () => {
  const [flash, settled] = headless([
    { event: 'blocked', now_ms: 0, duration_ms: 0 },
    { event: 'check', now_ms: 3000, duration_ms: 0 },
  ]);
  assert.equal(flash.state, 'blocked');
  assert.equal(flash.text, 'Rule is on');
  assert.equal(flash.width, 55);
  assert.equal(flash.height, 55);
  assert.equal(settled.state, 'idle');
  assert.equal(settled.width, 55);
});
test('dictation_states_flow_from_hold_to_idle', () => {
  const states = headless([
    { event: 'ptt_start', now_ms: 0, duration_ms: 0 },
    { event: 'ptt_end', now_ms: 100, duration_ms: 0 },
    { event: 'thinking', now_ms: 150, duration_ms: 0 },
    { event: 'speaking', now_ms: 200, duration_ms: 0 },
    { event: 'idle', now_ms: 300, duration_ms: 0 },
  ]);
  assert.deepEqual(states.map((state) => state.state), ['held', 'listening', 'thinking', 'speaking', 'idle']);
  assert.deepEqual(states.map((state) => [state.width, state.height, state.bars]), states.map(() => [55, 55, 0]));
  assert.equal(states[2].text, '');
  assert.equal(states[3].text, '');
});
test('quiet_timer_only_appears_for_an_active_timed_pass', () => {
  const [started, cleared] = headless([
    { event: 'timer_start', now_ms: 0, duration_ms: 252000 },
    { event: 'timer_stop', now_ms: 1000, duration_ms: 0 },
  ]);
  assert.equal(started.timer, '04:12');
  assert.equal(cleared.timer, '');
});
test('panel_configuration_is_non_activating_and_always_on_top', () => {
  const panel = src('native/panel.rs');
  for (const flag of ['NSWindowStyleMask::NonactivatingPanel', 'setOpaque(false)', 'NSColor::clearColor()',
                      'setHasShadow(false)', 'setLevel(25)', 'setHidesOnDeactivate(false)',
                      'NSWindowCollectionBehavior(337)', 'canBecomeMainWindow']) {
    assert.ok(panel.includes(flag), flag);
  }
  assert.doesNotMatch(readFileSync(resolve(ROOT, 'ui/Cargo.toml'), 'utf8'), /wry|tao/, 'no WebView crates');
  assert.match(src('native/app.rs'), /Panel::new\(mtm, win, primary_h\)/);
});

test('semantic_state_colors_and_thinking_dots_are_configured', () => {
  const palette = src('native/palette.rs');
  const dark = palette.slice(palette.indexOf('pub const DARK'), palette.indexOf('pub const LIGHT'));
  const light = palette.slice(palette.indexOf('pub const LIGHT'), palette.indexOf('pub fn palette'));
  const mono = { fill: ['0x11', '0xF0'], hover: ['0x1C', '0xFF'], border: ['0x44', '0xB0'], ink: ['0xF2', '0x14'],
    muted: ['0x8E', '0x6E'], listen: ['0xFF', '0x11'], think: ['0xD6', '0x3D'], speak: ['0xB4', '0x55'] };
  for (const [name, [d, l]] of Object.entries(mono)) {
    assert.match(dark, gray(name, `hex\\(${d}\\)`), `dark ${name} ${d}`);
    assert.match(light, gray(name, `hex\\(${l}\\)`), `light ${name} ${l}`);
  }
  assert.doesNotMatch(palette, /chevron|NSMenu/);
  assert.match(palette, /pub fn dot_pulse/);
  assert.match(palette, /index as f64 \* 180\.0/);
  assert.match(palette, /cycle = 1200\.0/);
  // The pill itself no longer draws dots (only its mark); the pulse math stays in the palette.
  assert.doesNotMatch(src('native/pill_layers.rs'), /dot_pulse|make\(3, DOT/);
  const out = replay([msg(0, st('thinking')), { t: 1000, op: 'query' }]);
  assert.deepEqual([out[1].state, out[1].eye], ['thinking', 26], 'thinking keeps the eye');
});

test('headless_tests_never_grab_the_microphone_or_open_windows', () => {
  const mod = src('pill_probes/mod.rs');
  assert.match(mod, /--headless/);
  assert.match(mod, /--controller-probe/);
  assert.doesNotMatch(mod + src('state.rs') + src('native/controller.rs'), /AVAudio|microphone|NSWindow|NSPanel/);
  const [idle] = headless([{ event: 'idle', now_ms: 0, duration_ms: 0 }]);
  assert.equal(idle.state, 'idle');
});

test('hover_events_change_nothing_and_the_pill_keeps_its_size', () => {
  const out = replay([
    { t: 0, op: 'msg', msg: st('idle') },
    msg(10, { state: 'hover_on' }), msg(20, { state: 'hover_off' }),
    { t: 30, op: 'hover', on: true }, { t: 40, op: 'hover', on: false },
    msg(100, st('speaking')), msg(120, { type: 'audio_level', level: 1 }), msg(1000, st('speaking')),
  ]);
  for (const i of [1, 2, 3, 4, 6, 7]) assert.deepEqual(out[i].size, [55, 55], `step ${i}: the same size`);
  assert.deepEqual([out[3].posts, out[4].posts], [[], []], 'hover sends no word');
  const palette = src('native/palette.rs');
  assert.match(palette, /const WEIGHTS_7/);
  assert.doesNotMatch(palette, /MAEVE/);
  const layers = src('native/pill_layers.rs');
  assert.doesNotMatch(layers, /pill_colors\(/, 'no per-state colors: one look in every state');
  assert.match(layers, /look\(p, is_solid\(ctrl\)\)/, 'only the solid flag changes the look');
  assert.doesNotMatch(layers, /:hover/);
});

test('hold_and_click_actions_are_written_with_stdout_flush', () => {
  const out = replay([
    { t: 0, op: 'hotkey_down' }, { t: 150, op: 'hotkey_up' }, { t: 1000, op: 'hotkey_down' }, { t: 1500, op: 'hotkey_up' },
    msg(2000, st('thinking')), { t: 2100, op: 'hotkey_down' },
  ]);
  const lost = replay([{ t: 0, op: 'hotkey_down' }, { t: 1000, op: 'lost_up' }, { t: 1500, op: 'query' }]);
  assert.deepEqual(out.slice(0, 6).map((r) => r.posts), [['ptt_start'], ['ptt_cancel'], ['ptt_start'], ['ptt_end'], [], ['stop', 'ptt_start']]);
  assert.deepEqual(replay([{ t: 0, op: 'down' }])[0].posts, [], 'a mouse press never starts listening');
  assert.deepEqual(lost[2].posts, [], 'a lost mouse up does not end a shortcut hold');
  const native = src('native/mod.rs');
  const emit = native.slice(native.indexOf('pub fn emit'), native.indexOf('pub fn write_action'));
  assert.match(emit, /stdout\(\)\.lock\(\)/);
  assert.match(emit, /out\.flush\(\)/);
  assert.match(native, /pub fn write_action[\s\S]*emit\(action\)/, 'file actions also go to stdout');
  const app = src('native/app.rs');
  assert.match(app, /a => write_action\(a\)/);
  assert.match(app, /LeftMouseDown/);
  assert.match(app, /LeftMouseUp/);
  assert.match(app, /pointer_down\(Source::Hotkey/);
  assert.doesNotMatch(app, /pointer_down\(Source::Mouse/, 'only the shortcut holds to talk');
  assert.match(src('native/controller.rs'), /held_for <= 200\.0/);
});

test('quiet_timer_tracks_active_time_limit_and_returns_idle', () => {
  const [offStart] = headless([{ event: 'timer_start', now_ms: 0, duration_ms: 185000 }]);
  assert.equal(offStart.state, 'idle');
  assert.equal(offStart.dash, false);
  const [onStart, onStop] = headless(
    [
      { event: 'timer_start', now_ms: 0, duration_ms: 185000 },
      { event: 'timer_stop', now_ms: 1000, duration_ms: 0 },
    ],
    ['--quiet-timer'],
  );
  assert.equal(onStart.state, 'timer');
  assert.equal(onStart.text, '03:05');
  assert.equal(onStart.width, 55);
  assert.equal(onStart.height, 55);
  assert.equal(onStop.state, 'idle');
  assert.equal(onStop.timer, '');
  assert.equal(onStop.dash, false);
  const dir = mkdtempSync(join(tmpdir(), 'leko-pill-timer-'));
  try {
    writeFileSync(join(dir, 'pill-events.json'), JSON.stringify({
      version: 1, event: 'tick', usage_timer_seconds: 185, at: '2026-01-01T12:00:00Z',
    }));
    const [defaultOff] = timerProbe([{ dir, now_epoch: 1767268802 }]);
    assert.equal(defaultOff.quiet, false);
    assert.equal(defaultOff.update, 'none');
    writeFileSync(join(dir, 'pill-config.json'), JSON.stringify({ quietTimer: true }));
    const [started, stopped] = timerProbe([
      {
        dir,
        now_epoch: 1767268802,
        events: { version: 1, event: 'tick', usage_timer_seconds: 185, at: '2026-01-01T12:00:00Z' },
      },
      {
        dir,
        now_epoch: 1767268805,
        events: { version: 1, event: 'tick', usage_timer_seconds: null, at: '2026-01-01T12:00:04Z' },
      },
    ]);
    assert.equal(started.quiet, true);
    assert.equal(started.update, 'timer_start');
    assert.equal(started.timer, '03:05');
    assert.equal(stopped.update, 'timer_stop');
    assert.equal(stopped.timer, '');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
  assert.match(src('native/app.rs'), /self\.ctrl\.quiet = config\.quiet/);
});

test('quiet_timer_respects_15_minute_threshold_and_returns_idle', () => {
  const dir = mkdtempSync(join(tmpdir(), 'leko-pill-threshold-'));
  try {
    writeFileSync(join(dir, 'pill-config.json'), JSON.stringify({ quietTimer: true, timerThresholdMinutes: 15 }));
    const [above, inside, cleared] = timerProbe([
      { dir, now_epoch: 1767268802, events: { version: 1, event: 'tick', usage_timer_seconds: 1200, at: '2026-01-01T12:00:00Z' } },
      { dir, now_epoch: 1767268803, events: { version: 1, event: 'tick', usage_timer_seconds: 600, at: '2026-01-01T12:00:01Z' } },
      { dir, now_epoch: 1767268804, events: { version: 1, event: 'tick', usage_timer_seconds: 1000, at: '2026-01-01T12:00:02Z' } },
    ]);
    assert.equal(above.update, 'none');
    assert.equal(inside.update, 'timer_start');
    assert.equal(inside.timer, '10:00');
    assert.equal(cleared.update, 'timer_stop');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('reply_card_streams_text_renders_table_and_handles_hover_and_escape', () => {
  const [opened, speaking, _idle, _hover, stayed, _unhover, escaped] = headless([
    {
      event: 'reply_card',
      now_ms: 0,
      text: 'Upcoming countdowns across active rules.',
      columns: ['Rule', 'Kind', 'Remaining'],
      rows: [['Safari', 'Time Limit', '04:12'], ['Notes', 'Timed Pass', '08:00']],
    },
    { event: 'speaking', now_ms: 100, duration_ms: 2400 },
    { event: 'idle', now_ms: 500 },
    { event: 'card_hover_on', now_ms: 1000 },
    { event: 'check', now_ms: 6000 },
    { event: 'card_hover_off', now_ms: 6100 },
    { event: 'escape', now_ms: 6200 },
  ]);
  assert.equal(opened.card_active, true);
  assert.equal(opened.card_width, 380);
  assert.deepEqual(opened.card_columns, ['Rule', 'Kind', 'Remaining']);
  assert.equal(opened.card_rows.length, 2);
  assert.equal(speaking.state, 'speaking');
  assert.equal(stayed.card_active, true);
  assert.equal(escaped.card_active, false);
  const [fromThinking, forced] = headless([
    { event: 'thinking', now_ms: 0 },
    { event: 'reply_card', now_ms: 50, text: 'Brief reply' },
    { event: 'ptt_start', now_ms: 100 },
    { event: 'force_release', now_ms: 200 },
  ]).filter((_, idx) => idx === 1 || idx === 3);
  assert.equal(fromThinking.state, 'idle'); assert.equal(fromThinking.card_active, true);
  assert.equal(forced.state, 'idle');
  const [, settled] = headless([
    { event: 'reply_card', now_ms: 0, text: 'Brief reply' },
    { event: 'card_hover_on', now_ms: 100 },
    { event: 'check', now_ms: 5000 },
    { event: 'escape', now_ms: 5100 },
  ]).slice(2);
  assert.equal(settled.card_active, false);
  assertNativeCardSource();
  const [thinking] = replay([msg(0, st('thinking', { query: 'What is on today?' }))]).slice(-1);
  assert.equal(thinking.card.active, true); assert.equal(thinking.card.query, 'What is on today?'); assert.match(thinking.card.body, /Thinking/);
});

// The reveal, table, close X and sizes of the native card.
function assertNativeCardSource() {
  const flow = src('native/card_flow.rs');
  assert.match(flow, /fn stream_text/);
  assert.match(src('native/reveal/tokens.rs'), /pub fn tokenize/);
  assert.match(src('native/reveal/tokens.rs'), /pub fn token_weight/);
  assert.match(flow, /fn start_token_stream/);
  assert.match(flow, /"duration_ms"/);
  assert.match(src('native/reveal/tokens.rs'), /"word_timings_ms"/);
  assert.match(src('native/controller.rs'), /"force_release" => self\.release_hold\(true, now\)/);
  assert.match(src('native/controller.rs'), /"cancel" && self\.card\.active/);
  assert.match(src('native/controller/thread_actions.rs'), /Open::Menu => match self\.thread\.menu\.lists\.page_action\(row\) \{[\s\S]{0,200}Some\(Action::Exit\) => self\.exit_tap\(now\)/);
  assert.match(flow, /pub fn can_dismiss_outside/);
  const cardRs = src('native/card_layers.rs');
  assert.match(cardRs + src('corner_column/mod.rs'), /CARD_W: f64 = crate::corner_column::COLUMN_W;[^]*COLUMN_W: f64 = 372\.0/);
  assert.match(src('native/thread/corner_menu.rs'), /TOP_MARGIN: f64 = 6\.0/);
  assert.match(src('native/app.rs'), /open_in_place::bar_rect\(self\.slot, screen, self\.card\.card_h\)/, 'the bar opens on the pill');
  assert.match(src('native/thread/bubble_layers.rs'), /user_bubble/);
  assert.match(src('native/model_strip/strip_layers.rs'), /Hot::Row\(i\)/);
  const palette = src('native/palette.rs');
  assert.match(palette, /close_hover_bg: tint\(1\.0, 0\.14\)/);
  assert.match(palette, /close_hover_ink: hex\(0xFF\)/);
  assert.match(palette, /close_hover_bg: tint\(0\.0, 0\.10\)/);
  assert.match(palette, /close_hover_ink: hex\(0x0A\)/);
  assert.match(src('native_input.rs'), /fn poll_outside_click/);
  assert.match(palette, /pub fn think_pulse/);
}

test('stop_during_thinking_or_speaking_shows_the_stopped_state', () => {
  const fromThinking = headless([{ event: 'ptt_start', now_ms: 0 }, { event: 'ptt_end', now_ms: 300 }, { event: 'thinking', now_ms: 320 }, { event: 'stop', now_ms: 500 }, { event: 'check', now_ms: 2000 }]);
  assert.deepEqual(fromThinking.map((s) => s.state), ['held', 'listening', 'thinking', 'stopped', 'idle']);
  assert.equal(fromThinking[3].text, '');
  assert.equal(fromThinking[3].width, 55);
  assert.equal(fromThinking[3].bars, 0);
  const fromSpeaking = headless([{ event: 'speaking', now_ms: 0 }, { event: 'stop', now_ms: 200 }, { event: 'check', now_ms: 1600 }]);
  assert.deepEqual(fromSpeaking.map((s) => s.state), ['speaking', 'stopped', 'idle']);
  const palette = src('native/palette.rs');
  for (const line of ['stop: hex(0x74),', 'stop_border: tint(1.0, 0.13),', 'stop: hex(0x70),', 'stop_border: tint(0.0, 0.16),']) {
    assert.ok(palette.includes(line), line);
  }
  assert.doesNotMatch(palette, /"stopped" =>/, 'stopped has no colors of its own: one look in every state');
  const ctrl = src('native/controller.rs');
  assert.match(src('native/controller/thread_actions.rs'), /self\.state == "thinking" \|\| self\.state == "speaking"/);
  assert.match(src('native/thread/hold_rule.rs'), /posts: &\["stop", "ptt_start"\]/);
  const mouse = replay([msg(0, st('speaking')), { t: 100, op: 'down' }]);
  assert.deepEqual([mouse[1].state, mouse[1].posts], ['speaking', []], 'a mouse press during speech changes nothing');
  const press = replay([msg(0, st('speaking')), { t: 100, op: 'hotkey_down' }, { t: 200, op: 'hotkey_up' }]);
  assert.deepEqual([press[1].state, press[1].posts], ['held', ['stop', 'ptt_start']], 'a shortcut press during speech stops it and listens');
  assert.deepEqual([press[2].state, press[2].posts], ['stopped', ['ptt_cancel']], 'a quick release only stops');
});

test('late_thinking_after_stop_does_not_revive_thinking_state', () => {
  const states = headless([{ event: 'ptt_start', now_ms: 0 }, { event: 'thinking', now_ms: 300 }, { event: 'stop', now_ms: 400 }, { event: 'thinking', now_ms: 500, query: 'late query' }, { event: 'check', now_ms: 1800 }]);
  assert.deepEqual(states.map((s) => s.state), ['held', 'thinking', 'stopped', 'stopped', 'idle']);
  assert.equal(states[3].card_active, false);
  const late = replay([{ t: 0, op: 'hotkey_down' }, msg(300, st('thinking')), { t: 400, op: 'hotkey_down' }, msg(500, st('thinking', { query: 'late query' })), { t: 550, op: 'hotkey_up' }, msg(600, st('thinking', { query: 'late query' }))]);
  assert.equal(late[3].state, 'held', 'a late thinking does not end the new hold');
  assert.equal(late[5].state, 'stopped', 'and it does not revive the pill after a quick release');
  assert.equal(late[5].card.active, false);
  assert.match(src('native/controller.rs'), /fn stopped_guard\(&self\) -> bool \{ self\.state == "stopped" && self\.local\.is_some\(\) \}/);
});
test('pill config hot reload preserves custom position', () => {
  const dir = mkdtempSync(join(tmpdir(), 'leko-pill-reload-'));
  try {
    const position = join(dir, 'pill-position.json'); const custom = '[220,480,44]'; writeFileSync(position, custom);
    const base = { theme: 'dark', anchor: 'bottom-center', quietTimer: false, timerThresholdMinutes: 15 };
    const queries = ['light', true, 5].map((value, i) => ({ before: base, after: { ...base, [['theme', 'quietTimer', 'timerThresholdMinutes'][i]]: value }, position }));
    const result = spawnSync(PILL, ['--settings-probe'], { input: queries.map((q) => JSON.stringify(q)).join('\n') + '\n', encoding: 'utf8' });
    assert.equal(result.status, 0, result.stderr);
    const [theme, quiet, threshold] = result.stdout.trim().split('\n').map((line) => JSON.parse(line));
    assert.equal(theme.theme_script, "document.body.dataset.theme='light';"); assert.equal(theme.anchor, null);
    assert.equal(quiet.quiet_script, 'window.__leko_config.quietTimer=true;'); assert.equal(quiet.anchor, null);
    assert.equal(threshold.theme_script, null); assert.equal(threshold.anchor, null);
    assert.equal(readFileSync(position, 'utf8'), custom);
    const app = src('native/app.rs');
    assert.match(app, /PollSignal::Settings\(update\)/); assert.match(app, /self\.palette = palette\(&config\.theme\)/);
    assert.doesNotMatch(app, /evaluate_script|webview/);
  } finally { rmSync(dir, { recursive: true, force: true }); }
});
