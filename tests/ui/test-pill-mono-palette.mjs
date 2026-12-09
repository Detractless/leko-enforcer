// Contract custom-rules-and-mono-pill, AC-010 to AC-012: the pill runtime files use only neutral
// colors, nothing but color values changed from main at 3a4d187, and the five states still read
// apart and stay readable in both themes (WCAG 2 contrast math).
import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const MAIN = '3a4d187';
const WEB = 'ui/src/web';
const RUNTIME = ['tokens.css', 'pill.css', 'card.css', 'pill.js', 'pill.html'].map((name) => `${WEB}/${name}`);
const STYLED = ['tokens.css', 'pill.css', 'card.css'].map((name) => `${WEB}/${name}`);

const read = (path) => readFileSync(resolve(ROOT, path), 'utf8');
const git = (args) => execFileSync('git', args, { cwd: ROOT, encoding: 'utf8', maxBuffer: 1 << 24 });
const atMain = (path) => git(['show', `${MAIN}:${path}`]);
const sha = (text) => createHash('sha256').update(text).digest('hex');

// Every complete color literal: a hex value, or rgb()/rgba() with any digits and spacing inside.
const COLOR_LITERAL = /#[0-9a-fA-F]{3,8}\b|rgba?\([^)]*\)/g;
// One uniform token per literal, so a shorter or longer rgba() never changes the hash by itself.
const maskColors = (text) => text.replace(COLOR_LITERAL, 'COLOR');
const OTHER_COLOR_FUNCTIONS = /\b(?:hsla?|hwb|lab|lch|oklab|oklch|color)\(/;

// CSS named colors that carry a hue. The neutral ones (black, white, the grays, silver,
// gainsboro, whitesmoke, transparent, currentColor) are allowed.
const HUED_NAMES = new Set(`aliceblue antiquewhite aqua aquamarine azure beige bisque blanchedalmond blue
  blueviolet brown burlywood cadetblue chartreuse chocolate coral cornflowerblue cornsilk crimson cyan
  darkblue darkcyan darkgoldenrod darkgreen darkkhaki darkmagenta darkolivegreen darkorange darkorchid
  darkred darksalmon darkseagreen darkslateblue darkslategray darkslategrey darkturquoise darkviolet
  deeppink deepskyblue dodgerblue firebrick floralwhite forestgreen fuchsia ghostwhite gold goldenrod
  green greenyellow honeydew hotpink indianred indigo ivory khaki lavender lavenderblush lawngreen
  lemonchiffon lightblue lightcoral lightcyan lightgoldenrodyellow lightgreen lightpink lightsalmon
  lightseagreen lightskyblue lightslategray lightslategrey lightsteelblue lightyellow lime limegreen
  linen magenta maroon mediumaquamarine mediumblue mediumorchid mediumpurple mediumseagreen
  mediumslateblue mediumspringgreen mediumturquoise mediumvioletred midnightblue mintcream mistyrose
  moccasin navajowhite navy oldlace olive olivedrab orange orangered orchid palegoldenrod palegreen
  paleturquoise palevioletred papayawhip peachpuff peru pink plum powderblue purple rebeccapurple red
  rosybrown royalblue saddlebrown salmon sandybrown seagreen seashell sienna skyblue slateblue slategray
  slategrey snow springgreen steelblue tan teal thistle tomato turquoise violet wheat yellow
  yellowgreen`.split(/\s+/));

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

/** Custom properties of one rule block in tokens.css, by its exact selector. */
function tokenBlock(css, selector) {
  const start = css.indexOf(`${selector} {`);
  assert.ok(start >= 0, `tokens.css has a ${selector} block`);
  const body = css.slice(css.indexOf('{', start) + 1, css.indexOf('}', start));
  return Object.fromEntries([...body.matchAll(/(--[\w-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2].trim()]));
}

/** The dark (:root) and light (body[data-theme="light"]) token sets, light layered on dark. */
function themes() {
  const css = read(`${WEB}/tokens.css`);
  const dark = tokenBlock(css, ':root');
  return { dark, light: { ...dark, ...tokenBlock(css, 'body[data-theme="light"]') } };
}

/** A token's color in one theme, following var() references. */
function colorOf(theme, name, seen = []) {
  assert.ok(theme[name] !== undefined, `${name} is defined`);
  assert.ok(!seen.includes(name), `${name} does not refer to itself`);
  const ref = /^var\((--[\w-]+)\)$/.exec(theme[name]);
  if (ref) return colorOf(theme, ref[1], [...seen, name]);
  const color = channels(theme[name]);
  assert.ok(color, `${name} is a color: ${theme[name]}`);
  return color;
}

/** The first `property: var(--token)` and optional `opacity` inside one pill.css or card.css rule. */
function used(css, selector, property) {
  const at = css.indexOf(`\n${selector} {`);
  assert.ok(at >= 0, `rule ${selector}`);
  const body = css.slice(css.indexOf('{', at) + 1, css.indexOf('}', at));
  const token = new RegExp(`(?:^|[;\\s])${property}:[^;]*var\\((--[\\w-]+)\\)`).exec(body);
  assert.ok(token, `${selector} sets ${property} from a token`);
  const opacity = /(?:^|[;\s])opacity:\s*([\d.]+)/.exec(body);
  return { token: token[1], opacity: opacity ? Number(opacity[1]) : 1 };
}

function rustFiles(dir) {
  return readdirSync(resolve(ROOT, dir), { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return rustFiles(path);
    return entry.name.endsWith('.rs') ? [path] : [];
  });
}

test('runtime_pill_files_use_only_neutral_colors', () => {
  let literals = 0;
  for (const path of RUNTIME) {
    const text = read(path);
    for (const literal of text.match(COLOR_LITERAL) || []) {
      const color = channels(literal);
      assert.ok(color, `${path}: ${literal} must parse as a color`);
      assert.ok(color.r === color.g && color.g === color.b, `${path}: ${literal} is not neutral`);
      literals += 1;
    }
    assert.doesNotMatch(text, OTHER_COLOR_FUNCTIONS, `${path} uses a color function that can carry a hue`);
    const named = (text.match(/[A-Za-z][\w-]*/g) || []).filter((word) => HUED_NAMES.has(word.toLowerCase()));
    assert.deepEqual(named, [], `${path} uses a named color with a hue`);
  }
  assert.ok(literals >= 50, `the scan saw only ${literals} color values`);

  // No var() may fall back to a default: every token a runtime file reads is defined.
  const defined = new Set(STYLED.flatMap((path) => [...read(path).matchAll(/(--[\w-]+)\s*:/g)].map((m) => m[1])));
  for (const path of RUNTIME) {
    for (const [, name] of read(path).matchAll(/var\(\s*(--[\w-]+)/g)) {
      assert.ok(defined.has(name), `${path} reads ${name}, which no stylesheet defines`);
    }
  }
  for (const [label, theme] of Object.entries(themes())) {
    for (const name of Object.keys(theme).filter((key) => key.startsWith('--pill-') || key.startsWith('--color-'))) {
      if (/^\d/.test(theme[name])) continue;
      const color = colorOf(theme, name);
      assert.ok(color.r === color.g && color.g === color.b, `${label} ${name} is not neutral`);
    }
  }

  // Move mode and the close button hover are part of the pill too.
  const pillCss = read(`${WEB}/pill.css`);
  const moveMode = pillCss.slice(pillCss.indexOf('.leko-pill.move-mode {'));
  assert.ok((moveMode.match(COLOR_LITERAL) || []).length >= 6, 'move mode keeps its own glow colors');
  const tokensCss = read(`${WEB}/tokens.css`);
  assert.equal((tokensCss.match(/--pill-close-hover-(?:bg|border|ink):/g) || []).length, 6);
});

test('only_color_values_change_from_main', () => {
  assert.equal(maskColors('a: rgba(99,102,241,0.18);'), maskColors('a: rgba(255, 255, 255, 0.10);'));
  assert.equal(maskColors('b: #fff;'), maskColors('b: #1C1C1CFF;'));
  for (const path of STYLED) {
    const now = read(path);
    const before = atMain(path);
    assert.equal(sha(maskColors(now)), sha(maskColors(before)), `${path} changed more than color values`);
    assert.equal((now.match(COLOR_LITERAL) || []).length, (before.match(COLOR_LITERAL) || []).length, path);
  }
  for (const path of ['tokens.css', 'pill.css'].map((name) => `${WEB}/${name}`)) {
    assert.notEqual(sha(read(path)), sha(atMain(path)), `${path} should carry the new palette`);
  }

  const mainRust = git(['ls-tree', '-r', '--name-only', MAIN, 'ui/src']).split('\n').filter((p) => p.endsWith('.rs')).sort();
  const nowRust = rustFiles('ui/src').sort();
  assert.ok(mainRust.length >= 5, 'main has the pill window code');
  assert.deepEqual(nowRust, mainRust, 'no ui/src Rust file was added or removed');
  for (const path of [`${WEB}/pill.js`, `${WEB}/pill.html`, ...mainRust]) {
    assert.equal(sha(read(path)), sha(atMain(path)), `${path} must not change`);
  }
});

test('mono_states_stay_distinct_and_readable_in_both_themes', () => {
  const pillCss = read(`${WEB}/pill.css`);
  const cardCss = read(`${WEB}/card.css`);
  const fillToken = used(pillCss, '.leko-pill', 'background').token;
  const borders = {
    idle: used(pillCss, '.leko-pill', 'border').token,
    listen: used(pillCss, '.state-listening, .state-held', 'border-color').token,
    think: used(pillCss, '.state-thinking', 'border-color').token,
    speak: used(pillCss, '.state-speaking', 'border-color').token,
    stop: used(pillCss, '.state-stopped', 'border-color').token,
  };
  const marks = {
    idle: used(pillCss, '.dash', 'background'),
    listen: used(pillCss, '.bar', 'background'),
    think: used(pillCss, '.dots span', 'background'),
    speak: used(pillCss, '.state-speaking .bar', 'background'),
    stop: used(pillCss, '.state-stopped .bar', 'background'),
  };
  const card = { fill: used(cardCss, '.reply-card', 'background').token, ink: used(cardCss, '.reply-card', 'color').token };
  const ladder = ['listen', 'think', 'speak', 'stop'];

  for (const [label, theme] of Object.entries(themes())) {
    const fill = colorOf(theme, fillToken);
    const seenBorders = {};
    const seenMarks = {};
    const pairs = new Set();
    for (const state of Object.keys(borders)) {
      const border = over(colorOf(theme, borders[state]), fill);
      const mark = over(colorOf(theme, marks[state].token), fill, marks[state].opacity);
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
      const upperMark = over(colorOf(theme, marks[upper].token), fill, marks[upper].opacity);
      const lowerMark = over(colorOf(theme, marks[lower].token), fill, marks[lower].opacity);
      const apart = contrast(upperMark, lowerMark);
      assert.ok(apart >= 1.25, `${label} ${upper} and ${lower} marks are only ${apart.toFixed(2)}:1 apart`);
    }
    assert.notEqual(rgbKey(colorOf(theme, marks.listen.token)), rgbKey(colorOf(theme, marks.speak.token)));

    const cardInk = contrast(colorOf(theme, card.ink), colorOf(theme, card.fill));
    assert.ok(cardInk >= 7.0, `${label} card ink is only ${cardInk.toFixed(2)}:1 on the card fill`);
  }
});
