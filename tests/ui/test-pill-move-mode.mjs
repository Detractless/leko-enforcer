import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { mountPillVm } from "./test-pill-timings.mjs";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const PILL = resolve(ROOT, "target/release/leko-pill");

function settingsProbe(queries) {
  const input = queries.map((q) => JSON.stringify(q)).join("\n") + "\n";
  const result = spawnSync(PILL, ["--settings-probe"], { input, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim().split("\n").filter(Boolean).map((line) => JSON.parse(line));
}

const context = (vm) => vm.listeners.get("pill:contextmenu")({ preventDefault() {} });
test("right click toggles move mode", () => {
  const vm = mountPillVm(); context(vm); context(vm);
  assert.deepEqual(vm.posted, ["move_toggle", "move_toggle"]);
});
test("drag moves pill without voice actions", () => {
  const vm = mountPillVm(); context(vm);
  vm.listeners.get("pill:pointerdown")({ button: 0 });
  vm.listeners.get("pill:pointerup")({ button: 0 });
  assert.deepEqual(vm.posted, ["move_toggle", "move_start", "move_end"]);
});
test("pill styles match idle hover and move states", () => {
  const css = readFileSync(new URL("../../ui/src/web/pill.css", import.meta.url), "utf8");
  assert.match(css, /state-idle\.is-hovered \{ width: 72px; height: 24px;/);
  assert.match(css, /move-mode \{\s*width: 112px; height: 30px;/);
  assert.match(css, /move-mode \.dash \{ display: block;/);
});
test("keyboard moves and drops pill", () => {
  const vm = mountPillVm(); vm.ctx.window.__leko_keyboard_move();
  for (const key of ["ArrowRight", "Enter"]) vm.listeners.get("document:keydown")({ key, preventDefault() {} });
  assert.deepEqual(vm.posted, ["move_keyboard_start", "move_key_right", "move_key_commit"]);
});
test("move requests during active voice are ignored", () => {
  for (const state of ["thinking", "speaking"]) {
    const vm = mountPillVm(); vm.ctx.window.__leko_on_event({ state });
    context(vm); vm.ctx.window.__leko_keyboard_move();
    vm.ctx.window.__leko_on_event({ state: "reply_card", text: "hello" });
    context(vm); vm.ctx.window.__leko_keyboard_move();
    vm.ctx.window.__leko_on_event({ state: "speaking" });
    vm.ctx.window.__leko_on_event({ state: "idle" });
    assert.deepEqual(vm.posted, []);
    assert.equal(vm.els.pill.className.includes("move-mode"), false);
  }
});
test("voice starting during movement ends move mode", () => {
  for (const keyboard of [false, true]) {
    const vm = mountPillVm();
    if (keyboard) vm.ctx.window.__leko_keyboard_move(); else context(vm);
    vm.ctx.window.__leko_on_event({ state: "speaking" });
    assert.equal(vm.els.pill.className.includes("move-mode"), false);
    assert.equal(vm.els.pill.className.includes("state-speaking"), true);
    assert.deepEqual(vm.posted, keyboard ? ["move_keyboard_start", "move_key_interrupt"] : ["move_toggle", "move_toggle"]);
  }
});

test("move glow has window space above and below", () => {
  const css = readFileSync(new URL("../../ui/src/web/pill.css", import.meta.url), "utf8");
  assert.match(css, /html, body \{[^}]*padding: 0;/);
  assert.match(css, /body \{ padding: 0 0 44px 0; \}/);
});

test("anchor change snaps and other settings preserve position", () => {
  const dir = mkdtempSync(join(tmpdir(), "leko-pill-anchor-"));
  try {
    const position = join(dir, "pill-position.json");
    const custom = "[310,120,44]";
    const base = { theme: "dark", anchor: "bottom-center", quietTimer: false, timerThresholdMinutes: 15 };
    writeFileSync(position, custom);
    const [snap] = settingsProbe([{ before: base, after: { ...base, anchor: "top-right" }, position }]);
    assert.equal(snap.anchor, "top-right");
    assert.equal(snap.anchor_script, "document.body.dataset.anchor='top-right';");
    assert.equal(snap.position_exists, false);

    writeFileSync(position, custom);
    const [theme, quiet, threshold] = settingsProbe([
      { before: base, after: { ...base, theme: "light" }, position },
      { before: base, after: { ...base, quietTimer: true }, position },
      { before: base, after: { ...base, timerThresholdMinutes: 5 }, position },
    ]);
    for (const update of [theme, quiet, threshold]) {
      assert.equal(update.anchor, null);
      assert.equal(update.position_exists, true);
      assert.equal(readFileSync(position, "utf8"), custom);
    }

    const poll = readFileSync(new URL("../../ui/src/daily_driver/poll.rs", import.meta.url), "utf8");
    assert.match(poll, /if update\.anchor\.is_some\(\) \{[\s\S]*clear_saved_position\(position_path\)/);
    const main = readFileSync(new URL("../../ui/src/main.rs", import.meta.url), "utf8");
    assert.match(main, /if reset_position \{[\s\S]*restore_displays/);

    const empty = mkdtempSync(join(tmpdir(), "leko-pill-empty-"));
    try {
      const input = JSON.stringify({ dir: empty, now_epoch: 1767268802 }) + "\n";
      const probe = spawnSync(PILL, ["--timer-probe"], { input, encoding: "utf8" });
      assert.equal(probe.status, 0, probe.stderr);
      const missing = JSON.parse(probe.stdout.trim());
      assert.equal(missing.theme, "dark");
      assert.equal(missing.anchor, "bottom-center");
      assert.equal(missing.threshold, 15);
      writeFileSync(join(empty, "pill-config.json"), "{not json");
      const corruptProbe = spawnSync(PILL, ["--timer-probe"], { input, encoding: "utf8" });
      assert.equal(corruptProbe.status, 0, corruptProbe.stderr);
      const corrupt = JSON.parse(corruptProbe.stdout.trim());
      assert.equal(corrupt.threshold, 15);
      assert.equal(readFileSync(join(empty, "pill-config.json"), "utf8"), "{not json");
    } finally {
      rmSync(empty, { recursive: true, force: true });
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
