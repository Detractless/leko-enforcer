// Shared steps of the rule-card window tests: hand the live debug pill one card the way
// leko-voice does, read the card report, and press pieces by their reported rectangles.
import { click, debug, mid, outputLines, sleep, state } from './pill-probe.mjs';

/** Shows `extra` (the card payload and footer) as one finished reply and returns the card report. */
export async function showCard(pill, text, extra, query = 'Show me.') {
  pill.send(state('thinking', { query }));
  pill.send({ type: 'reply_card', text, query, duration_ms: 200, ...extra });
  pill.send(state('speaking', { duration_ms: 200 }));
  await sleep(900);
  pill.send(state('idle'));
  await sleep(600);
  return report(pill);
}

/** The card report; a zero-distance scroll first makes the pill draw again. */
export async function report(pill) {
  await debug(pill, { debug: 'scroll', dy: 0 });
  return (await debug(pill, { debug: 'rules' })).rules;
}

/** The rect of the first hit whose name starts with `name`, such as `Toggle(1)` or `Search`. */
export const hitRect = (r, name) => (r.hits.find((h) => h.hit === name) || r.list?.rows.find((h) => h.hit === name))?.rect;

/** A real click on the hit called `name`. */
export async function press(pill, r, name) {
  const rect = hitRect(r, name);
  if (!rect) throw new Error(`no ${name} hit in ${JSON.stringify([...r.hits, ...(r.list?.rows || [])].map((h) => h.hit))}`);
  await click(pill, mid(rect));
  await sleep(400);
  return report(pill);
}

/** The wire lines the pill printed that carry `action`. */
export const wire = (pill, action) => outputLines(pill).filter((l) => l.action === action);

/** The text pieces of the card, in draw order. */
export const texts = (r) => r.pieces.filter((p) => p.kind === 'text').map((p) => p.text);
