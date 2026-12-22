//! The pieces of the usage card: the wide switch, a list row, the ring, the day bars and a limit
//! bar. Each function adds pieces to a `Scene` at a y and returns the height it used.

use super::{Limit, Row, Usage};
use crate::native::inline_rules::card_shell::shell_layout::{Area, Mark, Measure, Paint, Piece, Scene, Zone, BODY_PT, CARD_W, PAD_L, PAD_R, SMALL_PT};
use crate::native::inline_rules::Hit;

pub const ROW_H: f64 = 24.0;
/// The width of the switch and of the list under it.
pub const LIST_W: f64 = 296.0;
/// The ring's hole and outer radius.
pub const RING: (f64, f64) = (44.0, 62.0);
pub const NAME_W: f64 = 150.0;
pub const TIME_W: f64 = 120.0;
const SWITCH_H: f64 = 24.0;
const ROW_TIME_W: f64 = 64.0;
const DOT: f64 = 9.0;
const BAR_H: f64 = 6.0;
const DAY_BAR_MAX: f64 = 32.0;
/// The hover key of the first day bar. No piece is marked with a day's key, so a day dims nothing.
const DAY_KEY: usize = 1000;

/// The gray of row `i`: the darkest first, and the palest for the row that sums the small ones.
fn step(i: usize, row: &Row) -> Paint { Paint::Step(if row.other { 24 } else { [92, 78, 65, 55, 46, 38][i.min(5)] }) }

/// What the pointer shows for a row: its name, then its time and share over how often it came up.
fn tip(row: &Row) -> [String; 2] { [row.name.clone(), [row.detail.as_str(), row.note.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join("\n")] }

/// The wide flat switch at `y`: one trough across the list and a flat thumb under the picked
/// word, with no outline. The left half answers `Hit::Pill(0)`, the right `Hit::Pill(1)`.
pub fn switch(m: Measure, out: &mut Scene, y: f64, labels: &[String; 2], picked: usize) -> f64 {
    out.boxed((PAD_L, y, LIST_W, SWITCH_H), [8.0; 4], Paint::Step(8), Paint::Clear, 1.0, "usage-switch");
    let half = (LIST_W - 4.0) / 2.0;
    for (i, label) in labels.iter().enumerate() {
        let seg = (PAD_L + 2.0 + half * i as f64, y + 2.0, half, SWITCH_H - 4.0);
        if i == picked { out.boxed(seg, [6.0; 4], Paint::Knob, Paint::Clear, 1.0, "usage-switch-on"); }
        let (tw, th) = m(label, SMALL_PT, 1.0e4);
        out.text((seg.0 + (half - tw) / 2.0, seg.1 + (seg.3 - th) / 2.0, tw + 2.0, th), label, SMALL_PT, if i == picked { Paint::Ink } else { Paint::Muted }, 1.0, false, false);
        out.hits.push((seg, Hit::Pill(i)));
    }
    SWITCH_H
}

/// Row `i` of the list at `y`: a dot in the row's gray, the name (cut with an ellipsis) and its
/// time. A faint box behind it shows while the pointer is on the row or on its ring slice.
pub fn row(m: Measure, out: &mut Scene, y: f64, i: usize, row: &Row) -> f64 {
    let area = (PAD_L, y, LIST_W, ROW_H);
    out.marks.push(Mark { piece: out.pieces.len(), key: i, glow: true });
    out.boxed(area, [6.0; 4], Paint::Step(8), Paint::Clear, 0.0, "usage-row-glow");
    out.boxed((PAD_L + 8.0, y + (ROW_H - DOT) / 2.0, DOT, DOT), [(DOT - 1.0) / 2.0; 4], step(i, row), Paint::Clear, 1.0, "usage-dot");
    let (name_x, time_x) = (PAD_L + 8.0 + DOT + 8.0, PAD_L + LIST_W - 8.0 - ROW_TIME_W);
    let (_, th) = m(&row.name, BODY_PT, 1.0e4);
    out.text((name_x, y + (ROW_H - th) / 2.0, time_x - 8.0 - name_x, th), &row.name, BODY_PT, Paint::Ink, 1.0, false, false);
    let (_, sh) = m(&row.time, SMALL_PT, 1.0e4);
    out.pieces.push(Piece::Mono { r: (time_x, y + (ROW_H - sh) / 2.0, ROW_TIME_W, sh), text: row.time.clone(), pt: SMALL_PT, paint: Paint::Muted });
    out.zones.push(Zone { area: Area::Rect(area), key: i, tip: tip(row) });
    ROW_H
}

/// The ring around `c`: one slice per row with use, in the row's gray and answering the pointer
/// like its row, or one pale whole ring when nothing was used. The caption sits under it.
pub fn ring(m: Measure, out: &mut Scene, c: (f64, f64), rows: &[Row], caption: &str) {
    let total: u64 = rows.iter().map(|r| r.seconds).sum();
    if total == 0 { out.pieces.push(Piece::Slice { c, radii: RING, turn: (0.0, 1.0), paint: Paint::Step(8), name: "usage-ring-empty" }); }
    let mut from = 0.0;
    for (i, row) in rows.iter().enumerate().filter(|(_, r)| r.seconds > 0) {
        let turn = (from, from + row.seconds as f64 / total as f64);
        from = turn.1;
        out.marks.push(Mark { piece: out.pieces.len(), key: i, glow: false });
        out.pieces.push(Piece::Slice { c, radii: RING, turn, paint: step(i, row), name: "usage-slice" });
        out.zones.push(Zone { area: Area::Ring { c, radii: RING, turn }, key: i, tip: tip(row) });
    }
    let (tw, th) = m(caption, SMALL_PT, 1.0e4);
    out.text((c.0 - tw / 2.0, c.1 + RING.1 + 8.0, tw + 2.0, th), caption, SMALL_PT, Paint::Muted, 1.0, false, false);
}

/// The day bars at `y`: the title, a link back to every day while one is picked, then a pale bar
/// per day (the picked one in ink, a one pixel line for a day with no use) over its date. Dates
/// thin out when the days are many, counted back from the last, and today's is in ink. Day `i`
/// answers `Hit::Pill(3 + i)` and the link `Hit::Pill(2)`.
pub fn day_bars(m: Measure, out: &mut Scene, y: f64, u: &Usage) -> f64 {
    let inner = CARD_W - PAD_L - PAD_R;
    let (_, th) = m(&u.days_title, SMALL_PT, 1.0e4);
    out.text((PAD_L, y, inner / 2.0, th), &u.days_title, SMALL_PT, Paint::Muted, 1.0, false, false);
    if u.day.is_some() {
        let (lw, lh) = m(&u.show_all, SMALL_PT, 1.0e4);
        let r = (CARD_W - PAD_R - lw - 2.0, y, lw + 2.0, lh);
        out.text(r, &u.show_all, SMALL_PT, Paint::Ink, 1.0, true, false);
        out.hits.push(((r.0 - 6.0, r.1 - 4.0, r.2 + 6.0, r.3 + 8.0), Hit::Pill(2)));
    }
    let top = y + th + 10.0;
    let slot = inner / u.days.len().max(1) as f64;
    let most = u.days.iter().map(|d| d.seconds).max().unwrap_or(0).max(1) as f64;
    let (base, wide, every) = (top + DAY_BAR_MAX, (slot * 0.62).clamp(3.0, 40.0).round(), (44.0 / slot).ceil().max(1.0) as usize);
    let (_, lh) = m("Dec 30", SMALL_PT, 1.0e4);
    for (i, day) in u.days.iter().enumerate() {
        let x = PAD_L + slot * i as f64;
        let cx = x + slot / 2.0;
        if day.seconds == 0 {
            out.line((cx - wide / 2.0, base - 1.0, wide, 1.0), Paint::Step(24));
        } else {
            let high = (DAY_BAR_MAX * day.seconds as f64 / most).round().max(3.0);
            let round = ((high - 1.0) / 2.0).min((wide - 1.0) / 2.0).min(3.0);
            out.boxed((cx - wide / 2.0, base - high, wide, high), [round, round, 0.0, 0.0], if u.day == Some(i) { Paint::Ink } else { Paint::Step(24) }, Paint::Clear, 1.0, "usage-day-bar");
        }
        if (u.days.len() - 1 - i) % every == 0 {
            let (lw, _) = m(&day.label, SMALL_PT, 1.0e4);
            let lx = (cx - lw / 2.0).min(CARD_W - PAD_R - lw - 2.0).max(PAD_L);
            out.text((lx, base + 4.0, lw + 2.0, lh), &day.label, SMALL_PT, if day.today || u.day == Some(i) { Paint::Ink } else { Paint::Muted }, 1.0, false, false);
        }
        let area = (x, top, slot, DAY_BAR_MAX + 4.0 + lh);
        out.hits.push((area, Hit::Pill(3 + i)));
        out.zones.push(Zone { area: Area::Rect(area), key: DAY_KEY + i, tip: [day.label.clone(), day.time.clone()] });
    }
    th + 10.0 + DAY_BAR_MAX + 4.0 + lh
}

/// A track with a fill of `share` (0 to 1) of its width.
fn bar(out: &mut Scene, (x, y, w): (f64, f64, f64), share: f64, fill: Paint, (track, name): (&'static str, &'static str)) {
    out.boxed((x, y, w, BAR_H), [BAR_H / 2.0; 4], Paint::Track, Paint::Clear, 1.0, track);
    let filled = (w * share.clamp(0.0, 1.0)).max(if share > 0.0 { BAR_H } else { 0.0 });
    if filled > 0.0 { out.boxed((x, y, filled, BAR_H), [BAR_H / 2.0; 4], fill, Paint::Clear, 1.0, name); }
}

/// A limit: the rule name, the used and allowed text on the right and a progress bar.
pub fn limit(m: Measure, out: &mut Scene, y: f64, held: &Limit) -> f64 {
    let (_, th) = m(&held.name, BODY_PT, 1.0e4);
    out.text((PAD_L, y, NAME_W + 100.0, th), &held.name, BODY_PT, Paint::Ink, 1.0, false, false);
    let (_, sh) = m(&held.text, SMALL_PT, 1.0e4);
    out.pieces.push(Piece::Mono { r: (CARD_W - PAD_R - TIME_W, y + (th - sh) / 2.0, TIME_W, sh), text: held.text.clone(), pt: SMALL_PT, paint: Paint::Muted });
    let share = if held.max == 0 { 0.0 } else { held.used as f64 / held.max as f64 };
    bar(out, (PAD_L, y + th + 6.0, CARD_W - PAD_L - PAD_R), share, Paint::Ink, ("limit-track", "limit-bar"));
    th + 6.0 + BAR_H + 10.0
}
