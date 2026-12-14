//! The pieces of the usage card: the pill groups, a bar row, the seven day strip and a limit bar.
//! Each function adds pieces to a `Scene` at a y and returns the height it used.

use super::{Day, Limit, Row};
use crate::native::inline_rules::card_shell::shell_layout::{Measure, Paint, Piece, Scene, BODY_PT, CARD_W, PAD_L, PAD_R, SMALL_PT};
use crate::native::inline_rules::Hit;

pub const ROW_H: f64 = 24.0;
pub const NAME_W: f64 = 150.0;
pub const TIME_W: f64 = 120.0;
const PILL_H: f64 = 24.0;
const BAR_H: f64 = 6.0;
pub const STRIP_H: f64 = 96.0;
const STRIP_BAR_MAX: f64 = 56.0;

/// The width `pills` will take for `labels`.
pub fn pills_width(m: Measure, labels: &[&str]) -> f64 { labels.iter().map(|l| (m(l, SMALL_PT, 1.0e4).0 + 20.0).ceil()).sum::<f64>() + 4.0 }

/// Two or more segments in one rounded group at `(x, y)`, the selected one filled. Segment `i`
/// answers `Hit::Pill(first + i)`. Returns the group's width.
pub fn pills(m: Measure, out: &mut Scene, (x, y): (f64, f64), labels: &[&str], selected: usize, first: usize) -> f64 {
    let widths: Vec<f64> = labels.iter().map(|l| (m(l, SMALL_PT, 1.0e4).0 + 20.0).ceil()).collect();
    let total: f64 = widths.iter().sum::<f64>() + 4.0;
    out.boxed((x, y, total, PILL_H), [PILL_H / 2.0; 4], Paint::Clear, Paint::CloseBorder, 1.0, "usage-pills");
    let mut at = x + 2.0;
    for (i, (label, w)) in labels.iter().zip(&widths).enumerate() {
        let seg = (at, y + 2.0, *w, PILL_H - 4.0);
        if i == selected { out.boxed(seg, [(PILL_H - 4.0) / 2.0; 4], Paint::UserBubble, Paint::ListenBorder, 1.0, "usage-pill-on"); }
        let (tw, th) = m(label, SMALL_PT, 1.0e4);
        let ink = if i == selected { Paint::Ink } else { Paint::Muted };
        out.text((seg.0 + (w - tw) / 2.0, seg.1 + (seg.3 - th) / 2.0, tw + 2.0, th), label, SMALL_PT, ink, 1.0, false, false);
        out.hits.push((seg, Hit::Pill(first + i)));
        at += w;
    }
    total
}

/// A track with a fill of `share` (0 to 1) of its width.
fn bar(out: &mut Scene, (x, y, w): (f64, f64, f64), share: f64, fill: Paint, (track, name): (&'static str, &'static str)) {
    out.boxed((x, y, w, BAR_H), [BAR_H / 2.0; 4], Paint::Track, Paint::Clear, 1.0, track);
    let filled = (w * share.clamp(0.0, 1.0)).max(if share > 0.0 { BAR_H } else { 0.0 });
    if filled > 0.0 { out.boxed((x, y, filled, BAR_H), [BAR_H / 2.0; 4], fill, Paint::Clear, 1.0, name); }
}

/// One row: the name (cut with an ellipsis), a bar sized against `most`, and the right column.
pub fn row(m: Measure, out: &mut Scene, y: f64, row: &Row, most: u64) -> f64 {
    let (_, th) = m(&row.name, BODY_PT, 1.0e4);
    out.text((PAD_L, y + (ROW_H - th) / 2.0, NAME_W, th), &row.name, BODY_PT, Paint::Ink, 1.0, false, false);
    let time_x = CARD_W - PAD_R - TIME_W;
    let bar_x = PAD_L + NAME_W + 8.0;
    let share = if most == 0 { 0.0 } else { row.seconds as f64 / most as f64 };
    bar(out, (bar_x, y + (ROW_H - BAR_H) / 2.0, time_x - 8.0 - bar_x), share, Paint::Ink, ("usage-track", "usage-bar"));
    let (_, sh) = m(&row.detail, SMALL_PT, 1.0e4);
    out.pieces.push(Piece::Mono { r: (time_x, y + (ROW_H - sh) / 2.0, TIME_W, sh), text: row.detail.clone(), pt: SMALL_PT, paint: Paint::Muted });
    ROW_H
}

/// The seven day strip: one vertical bar per day, today in ink and the rest muted, a one pixel
/// line for a day with no use, the day name under it and the total above it.
pub fn strip(m: Measure, out: &mut Scene, y: f64, days: &[Day]) -> f64 {
    if days.is_empty() { return 0.0; }
    let inner = CARD_W - PAD_L - PAD_R;
    let slot = inner / days.len() as f64;
    let most = days.iter().map(|d| d.seconds).max().unwrap_or(0).max(1) as f64;
    let base = y + STRIP_H - 16.0;
    for (i, day) in days.iter().enumerate() {
        let cx = PAD_L + slot * (i as f64 + 0.5);
        let paint = if day.today { Paint::Ink } else { Paint::Muted };
        let high = (STRIP_BAR_MAX * day.seconds as f64 / most).round();
        if day.seconds == 0 {
            out.line((cx - 9.0, base - 1.0, 18.0, 1.0), Paint::Muted);
        } else {
            out.boxed((cx - 9.0, base - high, 18.0, high), [3.0, 3.0, 0.0, 0.0], paint, Paint::Clear, 1.0, "usage-day-bar");
        }
        let (tw, th) = m(&day.time, SMALL_PT, slot);
        out.text((cx - tw / 2.0, base - high.max(1.0) - th - 3.0, tw + 2.0, th), &day.time, SMALL_PT, paint, 1.0, false, false);
        let (lw, lh) = m(&day.label, SMALL_PT, slot);
        out.text((cx - lw / 2.0, base + 3.0, lw + 2.0, lh), &day.label, SMALL_PT, paint, 1.0, false, false);
    }
    STRIP_H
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
