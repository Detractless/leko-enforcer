import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { replayOps } from "./test-pill-timings.mjs";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");
const PILL = process.env.LEKO_PILL_BIN || resolve(ROOT, "target/release/leko-pill");

function settingsProbe(queries) {
  const input = queries.map((q) => JSON.stringify(q)).join("\n") + "\n";
  const result = spawnSync(PILL, ["--settings-probe"], { input, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.trim().split("\n").filter(Boolean).map((line) => JSON.parse(line));
}

const src = (file) => readFileSync(resolve(ROOT, "ui/src", file), "utf8");
const msg = (t, message) => ({ t, op: "msg", msg: message });
const posts = (out) => out.flatMap((r) => r.posts);
test("right click toggles move mode", () => {
  const out = replayOps([{ t: 0, op: "right_click" }, { t: 10, op: "right_click" }]);
  assert.deepEqual(posts(out), ["move_toggle", "move_toggle"]);
  assert.deepEqual(out.map((r) => r.move_mode), [true, false]);
});

test("drag moves pill without voice actions", () => {
  const out = replayOps([
    { t: 0, op: "right_click" }, { t: 10, op: "down" }, { t: 20, op: "up" },
  ]);
  assert.deepEqual(posts(out), ["move_toggle", "move_start", "move_end"]);
});

test("pill styles match idle hover and move states", () => {
  const out = replayOps([
    { t: 0, op: "hover", on: true }, { t: 10, op: "hover", on: false },
    { t: 20, op: "right_click" }, { t: 30, op: "right_click" },
  ]);
  assert.deepEqual(out.map((r) => r.size), [[72, 24], [54, 16], [112, 30], [54, 16]]);
  assert.equal(out[2].dash, true, "move mode shows the dash");
  assert.equal(out[2].move_mode, true);
  assert.match(src("native/controller.rs"), /if move_mode \{ return \(112\.0, 30\.0\); \}/);
});

test("keyboard moves and drops pill", () => {
  const out = replayOps([
    { t: 0, op: "keyboard_move" }, { t: 10, op: "key", key: "right" }, { t: 20, op: "key", key: "commit" },
  ]);
  assert.deepEqual(posts(out), ["move_keyboard_start", "move_key_right", "move_key_commit"]);
  assert.equal(out[1].slot[0], out[0].slot[0] + 10, "right moves one 10 point step");
  assert.equal(out[2].move_mode, false, "Return drops the pill");
});

test("move requests during active voice are ignored", () => {
  for (const state of ["thinking", "speaking"]) {
    const out = replayOps([
      msg(0, { state }),
      { t: 10, op: "right_click" }, { t: 20, op: "keyboard_move" },
      msg(30, { state: "reply_card", text: "hello" }),
      { t: 40, op: "right_click" }, { t: 50, op: "keyboard_move" },
      msg(60, { state: "speaking" }), msg(70, { state: "idle" }),
    ]);
    assert.deepEqual(posts(out), [], state);
    assert.ok(out.every((r) => r.move_mode === false), state);
  }
});

test("voice starting during movement ends move mode", () => {
  for (const keyboard of [false, true]) {
    const out = replayOps([{ t: 0, op: keyboard ? "keyboard_move" : "right_click" }, msg(10, { state: "speaking" })]);
    assert.equal(out[1].move_mode, false);
    assert.equal(out[1].state, "speaking");
    assert.deepEqual(posts(out), keyboard ? ["move_keyboard_start", "move_key_interrupt"] : ["move_toggle", "move_toggle"]);
  }
});

test("move glow has window space above and below", () => {
  const card = src("card.rs");
  const num = (name) => Number(new RegExp(`${name}: f64 = ([\\d.]+)`).exec(card)[1]);
  const [windowH, inset, slotH] = [num("COMPACT_H"), num("CAPSULE_INSET"), num("SLOT_H")];
  assert.ok(inset >= 40, `${inset} points above the capsule`);
  assert.ok(windowH - inset - slotH >= 40, `${windowH - inset - slotH} points below the capsule`);
  const [out] = replayOps([{ t: 0, op: "right_click" }]);
  assert.deepEqual(out.slot.slice(2), [num("COMPACT_W"), slotH], "the slot is the capsule inside the larger window");
  assert.match(src("move_mode.rs"), /\(slot\.0, slot\.1 - CAPSULE_INSET, COMPACT_W, COMPACT_H\)/);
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

    const poll = readFileSync(new URL("../../../ui/src/daily_driver/poll.rs", import.meta.url), "utf8");
    assert.match(poll, /if update\.anchor\.is_some\(\) \{[\s\S]*clear_saved_position\(position_path\)/);
    const app = src("native/app.rs");
    assert.match(app, /if let Some\(anchor\) = update\.anchor \{[\s\S]*move_mode::restore_slot\(&self\.anchor/);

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
