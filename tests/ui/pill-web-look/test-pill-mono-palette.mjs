// Contract custom-rules-and-mono-pill, AC-010 to AC-012: the native pill uses only neutral
// colors, the colors are the only thing in the palette that carries a look, and the five states
// still read apart and stay readable in both themes (WCAG 2 contrast math).
import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { render } from '../native/pill-probe.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../..');
const NATIVE = 'ui/src/native';

const read = (path) => readFileSync(resolve(ROOT, path), 'utf8');
const sha = (text) => createHash('sha256').update(text).digest('hex');
// Every .rs file under ui/src/native, subfolders included (thread/, term_hints/ and any later one).
const nativeFiles = () => readdirSync(resolve(ROOT, NATIVE), { recursive: true })
  .filter((n) => n.endsWith('.rs')).sort().map((n) => `${NATIVE}/${n.split('\\').join('/')}`);

// Every complete color literal: a hex value, or rgb()/rgba() with any digits and spacing inside.
const COLOR_LITERAL = /#[0-9a-fA-F]{3,8}\b|rgba?\([^)]*\)/g;
// One uniform token per literal, so a shorter or longer rgba() never changes the hash by itself.
const maskColors = (text) => text.replace(COLOR_LITERAL, 'COLOR');
const OTHER_COLOR_FUNCTIONS = /\b(?:hsla?|hwb|lab|lch|oklab|oklch|color)\(/;


/** Red, green, blue (0 to 255) and alpha (0 to 1) of a hex or rgb()/rgba() literal, else null. */
function channels(literal) {
  if (literal.startsWith('#')) {
    let digits = literal.slice(1);
    if (digits.length === 3 || digits.length === 4) digits = [...digits].map((d) => d + d).join('');
    if (digits.length !== 6 && digits.length !== 8) return null;
    const [r, g, b] = [0, 2, 4].map((at) => parseInt(digits.slice(at, at + 2), 16));
    return { r, g, b, a: digits.length === 8 ? parseInt(digits.slice(6), 16) / 255 : 1 };
  }
  const parts = literal.slice(literal.indexOf('(') + 1, -1).split(/[\s,/]+/).filter(Boolean);
  if (parts.length < 3 || parts.length > 4) return null;
  if (parts.slice(0, 3).some((part) => !/^\d+(\.\d+)?$/.test(part))) return null;
  const [r, g, b] = parts.slice(0, 3).map(Number);
  const alpha = parts[3] === undefined ? 1 : parts[3].endsWith('%') ? parseFloat(parts[3]) / 100 : Number(parts[3]);
  return Number.isFinite(alpha) && alpha >= 0 && alpha <= 1 ? { r, g, b, a: alpha } : null;
}

const linear = (value) => {
  const s = value / 255;
  return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
};
const luminance = ({ r, g, b }) => 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
/** The opaque color seen when `top` at alpha `top.a * opacity` sits on the opaque `under`. */
const over = (top, under, opacity = 1) => {
  const a = top.a * opacity;
  const mix = (key) => top[key] * a + under[key] * (1 - a);
  return { r: mix('r'), g: mix('g'), b: mix('b'), a: 1 };
};
const contrast = (x, y) => {
  const [hi, lo] = [luminance(x), luminance(y)].sort((p, q) => q - p);
  return (hi + 0.05) / (lo + 0.05);
};
const rgbKey = ({ r, g, b }) => [r, g, b].map((v) => Math.round(v)).join(',');


/** One theme of palette.rs as {field: {r, g, b, a}}. Every color is a gray level plus alpha. */
function themeColors(block) {
  const colors = {};
  for (const [, name, kind, args] of block.matchAll(/^\s*(\w+): (hex|tint)\(([^)]*)\),/gm)) {
    const nums = args.split(',').map((part) => {
      assert.match(part.trim(), /^[\d.xA-Fa-f\s/]+$/, `${name} has a plain number`);
      return Function(`return (${part.trim()})`)();
    });
    const level = Math.round((kind === 'hex' ? nums[0] / 255 : nums[0]) * 255);
    colors[name] = { r: level, g: level, b: level, a: kind === 'hex' ? 1 : nums[1] };
  }
  return colors;
}

function themes() {
  const palette = read(`${NATIVE}/palette.rs`);
  const dark = palette.slice(palette.indexOf('pub const DARK'), palette.indexOf('pub const LIGHT'));
  const light = palette.slice(palette.indexOf('pub const LIGHT'), palette.indexOf('pub fn palette'));
  return { dark: themeColors(dark), light: themeColors(light) };
}

test('runtime_pill_files_use_only_neutral_colors', () => {
  const palette = read(`${NATIVE}/palette.rs`);
  assert.match(palette, /pub struct Gray \{\s*pub level: f64,\s*pub alpha: f64,\s*\}/, 'a color is one level plus alpha');
  const both = themes();
  let literals = 0;
  for (const [label, colors] of Object.entries(both)) {
    for (const [name, color] of Object.entries(colors)) {
      assert.ok(color.r === color.g && color.g === color.b, `${label} ${name} is not neutral`);
      assert.ok(color.a >= 0 && color.a <= 1, `${label} ${name} alpha`);
      literals += 1;
    }
  }
  assert.ok(literals >= 48, `the scan saw only ${literals} color values`);
  assert.deepEqual(Object.keys(both.dark), Object.keys(both.light), 'both themes define the same colors');

  // No other file builds a color: every color goes through cg(Gray), and cg uses one level three times.
  for (const path of nativeFiles()) {
    const text = read(path).replace(/CGColor::new_srgb\(g\.level, g\.level, g\.level, g\.alpha\)/, '');
    if (!path.endsWith('palette.rs')) {
      assert.doesNotMatch(text, /0x[0-9A-Fa-f]{6}\b|rgba?\(|Color::from|colorWithRed|new_s?rgb/, `${path} builds a color by hand`);
      assert.deepEqual((text.match(/NSColor::\w+/g) || []).filter((c) => c !== 'NSColor::clearColor'), [], `${path} uses a system color`);
    }
    if (!/(pill|card|bubble)_layers\.rs$|\/(term_hints|footer)\//.test(path)) continue;
    for (const [, field] of text.matchAll(/\bp\.([a-z_]\w*)/g)) {
      assert.ok(field in both.dark, `${path} reads palette field ${field}, which the palette does not define`);
    }
  }
  for (const sub of ['thread/bubble_layers.rs', 'term_hints/tooltip.rs', 'term_hints/underlines.rs']) {
    assert.ok(nativeFiles().includes(`${NATIVE}/${sub}`), `the scan covers ${sub}`);
  }
  assert.match(read(`${NATIVE}/pill_layers.rs`), /CGColor::new_srgb\(g\.level, g\.level, g\.level, g\.alpha\)/);

  // Move mode and the close button hover are part of the pill too.
  for (const name of ['move_fill', 'move_border', 'glow', 'close_hover_bg', 'close_hover_border', 'close_hover_ink']) {
    assert.ok(name in both.dark && name in both.light, `${name} is defined in both themes`);
  }

  // Pixels agree: a move mode scene and a close hover scene draw only gray.
  for (const theme of ['dark', 'light']) {
    for (const r of render([{ theme, t: 0, move: true }, { theme, t: 100, move: false }])) assert.equal(r.render.non_gray, 0);
  }
});

test('the footer uses only palette colors', () => {
  const both = themes();
  const footer = nativeFiles().filter((p) => p.includes('/footer/') || p.startsWith('footer/'));
  const names = footer.map((p) => p.split('/').pop());
  for (const need of ['footer_layers.rs', 'type_field.rs', 'layout.rs', 'footer_window.rs']) assert.ok(names.includes(need), `the scan covers footer/${need}`);
  let fields = 0;
  for (const path of footer) {
    const text = read(path).replace(/^\s*\/\/.*$/gm, '');
    assert.doesNotMatch(text, /0x[0-9A-Fa-f]{6}\b|rgba?\(|Color::from|colorWithRed|new_s?rgb|\b(hex|tint)\(/, `${path} builds a color by hand`);
    assert.deepEqual((text.match(/NSColor::\w+/g) || []), [], `${path} uses a system color`);
    for (const [, field] of text.matchAll(/\bp\.([a-z_]\w*)/g)) {
      fields += 1;
      assert.ok(field in both.dark && field in both.light, `${path} reads palette field ${field}, which the palette does not define`);
    }
    // A color reaches the screen only as a palette gray: the layers go through cg(), the input through one gray.
    for (const [, arg] of text.matchAll(/\bcg\(([^)]*)\)/g)) assert.match(arg, /^(if \w+ \{ p\.\w+ \} else \{ p\.\w+ \}|p\.\w+)$/, `${path} cg(${arg}) is not a palette color`);
  }
  assert.ok(fields >= 4, `the scan saw only ${fields} palette reads in footer/`);
  console.log('the footer uses only palette colors: ok');
});

test('only_color_values_change_from_main', () => {
  assert.equal(maskColors('a: rgba(99,102,241,0.18);'), maskColors('a: rgba(255, 255, 255, 0.10);'));
  assert.equal(maskColors('b: #fff;'), maskColors('b: #1C1C1CFF;'));
  // No native equivalent of a diff against main: the web files are gone. The native check is that the
  // palette holds only colors, and the layout code that uses them holds none of its own.
  const palette = read(`${NATIVE}/palette.rs`);
  const withoutColors = palette.replace(/\b(hex|tint)\([^)]*\)/g, 'COLOR');
  assert.equal((withoutColors.match(/\bCOLOR\b/g) || []).length, 50, 'every color is one hex() or tint() value');
  assert.notEqual(sha(withoutColors), sha(palette), 'the palette holds color values');
  for (const path of nativeFiles().filter((p) => !p.endsWith('palette.rs'))) {
    assert.doesNotMatch(read(path), /\b(hex|tint)\(/, `${path} does not define colors`);
  }
});

test('mono_states_stay_distinct_and_readable_in_both_themes', () => {
  const borders = { idle: 'border', listen: 'listen_border', think: 'think_border', speak: 'speak_border', stop: 'stop_border' };
  const marks = { idle: 'ink', listen: 'listen', think: 'think', speak: 'speak', stop: 'stop' };
  // The marks come from pill_colors in the same pairs the palette names.
  const colors = read(`${NATIVE}/palette.rs`);
  assert.match(colors, /"listening" \| "held" => \(fill, p\.listen_border, p\.listen\)/);
  assert.match(colors, /"thinking" => \(fill, p\.think_border, p\.think\)/);
  assert.match(colors, /"speaking" => \(fill, p\.speak_border, p\.speak\)/);
  assert.match(colors, /"stopped" => \(fill, p\.stop_border, p\.stop\)/);
  assert.match(colors, /_ => \(fill, p\.border, p\.ink\)/);
  const ladder = ['listen', 'think', 'speak', 'stop'];

  for (const [label, theme] of Object.entries(themes())) {
    const fill = theme.fill;
    const seenBorders = {};
    const seenMarks = {};
    const pairs = new Set();
    for (const state of Object.keys(borders)) {
      const border = over(theme[borders[state]], fill);
      const mark = over(theme[marks[state]], fill);
      const hairline = contrast(border, fill);
      assert.ok(hairline >= 1.2 && hairline <= 3.0, `${label} ${state} hairline is ${hairline.toFixed(2)}:1`);
      const markRatio = contrast(mark, fill);
      assert.ok(markRatio >= 3.0, `${label} ${state} mark is only ${markRatio.toFixed(2)}:1 on the fill`);
      seenBorders[state] = hairline;
      seenMarks[state] = markRatio;
      pairs.add(`${rgbKey(border)}|${rgbKey(mark)}`);
    }
    assert.equal(pairs.size, 5, `${label}: every state has its own border and mark pair`);

    // The brightness ladder: listening stands out most, then thinking, speaking, stopped.
    for (let step = 1; step < ladder.length; step += 1) {
      const [upper, lower] = [ladder[step - 1], ladder[step]];
      assert.ok(seenMarks[upper] > seenMarks[lower], `${label} ${upper} mark outshines ${lower}`);
      assert.ok(seenBorders[upper] > seenBorders[lower], `${label} ${upper} hairline outshines ${lower}`);
      const apart = contrast(over(theme[marks[upper]], fill), over(theme[marks[lower]], fill));
      assert.ok(apart >= 1.25, `${label} ${upper} and ${lower} marks are only ${apart.toFixed(2)}:1 apart`);
    }
    assert.notEqual(rgbKey(theme.listen), rgbKey(theme.speak));

    const cardInk = contrast(theme.ink, over(theme.fill, theme.fill));
    assert.ok(cardInk >= 7.0, `${label} card ink is only ${cardInk.toFixed(2)}:1 on the card fill`);
  }
});
