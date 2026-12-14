// Shared probe helpers for the native term tests: the term report, pointer moves and the
// replies that carry terms. Runs against the debug pill.
import { debug, sleep } from '../pill-probe.mjs';

export const RICH = 'Topic-Detected Websites share one theme. Every rule has a target and a schedule. A penalty closes the app, a seal keeps it safe and a pass is a break. Write a Custom Website Rule in your words or plan around a Pomodoro Schedule.';
export const PLAIN = 'Sure. Here is the plan for the day: start with the first task, keep the second for after lunch, and leave the rest for tomorrow.';
/** Keep this far inside the thread view, clear of the top and bottom fades. */
export const FADE = 30;

/** The pill's term report: marks, view, the hot term and its layers, and the lookup count. */
export async function hints(pill, extra = {}) { return (await debug(pill, { debug: 'terms', ...extra })).terms; }
export const move = (pill, p) => debug(pill, { debug: 'mouse', kind: 'moved', x: p.x, y: p.y });
export const centre = (m) => ({ x: m.rect[0] + m.rect[2] / 2, y: m.rect[1] + m.rect[3] / 2 });
export const safe = (t, m) => m.rect[1] >= t.view[1] + FADE && m.rect[1] + m.rect[3] + 4 <= t.view[1] + t.view[3] - FADE;
export const seen = (t) => t.marks.filter((m) => safe(t, m));
/** A thread spot with no term under it: the left padding, halfway down the view. */
export const blank = (t) => ({ x: t.view[0] + 6, y: t.view[1] + t.view[3] / 2 });
export const closeCard = async (pill) => { pill.send({ type: 'card_dismiss' }); await sleep(1500); };
