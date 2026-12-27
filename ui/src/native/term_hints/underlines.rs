//! Where each term sits in a reply bubble, from the same Core Text layout the text layer draws
//! with, and one dotted underline layer per bubble. The text layer itself is never touched,
//! so the bubble keeps its size and line breaks.

use super::term_spans::Span;
use crate::native::palette::Gray;
use crate::native::pill_layers::{cg, named};
use crate::native::Rect;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2::AnyThread;
use objc2_app_kit::{NSFont, NSFontAttributeName};
use objc2_core_foundation::{CFRetained, CFAttributedString, CFRange, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGMutablePath, CGPath};
use objc2_core_text::{CTFrame, CTFramesetter, CTLine};
use objc2_foundation::{NSAttributedString, NSDictionary, NSString};
use objc2_quartz_core::{CALayer, CAShapeLayer};
use std::ptr::NonNull;

/// The underline is its words' colour at this share of their opacity.
pub const UNDER_ALPHA: f64 = 0.55;
/// The underline sits this far under the baseline.
const UNDER_BASELINE: f64 = 2.0;
/// Dot width and the widest gap of the dotted line, in points. The gaps stretch a little so
/// a dot sits at both ends of every piece.
const DOT_W: f64 = 1.5;
const DOT_GAP: f64 = 1.5;

/// One piece of an underlined term on one line, in content coordinates. A two-word term that
/// wraps gives one piece per line.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub term: usize,
    /// Which found term this is, so the two pieces of a wrapped term share it.
    pub span: usize,
    /// x, line top, width, line height: the area the pointer hovers.
    pub area: Rect,
    /// Where the dotted line is drawn: its left and right end (the word's ink) and its height.
    pub ink: (f64, f64),
    pub line_y: f64,
    pub baseline: f64,
}

/// `text` in `font`, as the toll-free Core Foundation string Core Text takes.
fn attributed(text: &str, font: &NSFont) -> Retained<NSAttributedString> {
    let key: &NSString = unsafe { NSFontAttributeName };
    let value: &AnyObject = font;
    let attrs = NSDictionary::from_slices(&[key], &[value]);
    let s = NSString::from_str(text);
    unsafe { NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &s, Some(&attrs)) }
}

fn as_cf(attr: &NSAttributedString) -> &CFAttributedString { unsafe { &*(attr as *const NSAttributedString as *const CFAttributedString) } }

/// Where the ink of `word` starts and ends, from its pen position: glyphs such as "p" or "c"
/// begin a little after the pen, so the line starts under the letter, not under the gap.
fn ink_edges(word: &[u16], font: &NSFont) -> (f64, f64) {
    let attr = attributed(&String::from_utf16_lossy(word), font);
    let line = unsafe { CTLine::with_attributed_string(as_cf(&attr)) };
    let b = unsafe { line.image_bounds(None) };
    (b.origin.x, b.origin.x + b.size.width)
}

/// `text` set in `font` inside a `w` x `h` frame, as Core Text lays it out for the text layer.
fn laid_out(text: &str, font: &NSFont, w: f64, h: f64) -> CFRetained<CTFrame> {
    let attr = attributed(text, font);
    let setter = unsafe { CTFramesetter::with_attributed_string(as_cf(&attr)) };
    let path = unsafe { CGPath::with_rect(CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(w, h)), std::ptr::null()) };
    unsafe { setter.frame(CFRange { location: 0, length: 0 }, &path, None) }
}

fn blank(unit: u16) -> bool { matches!(unit, 0x20 | 0x09 | 0x0A | 0x0D | 0xA0) }

/// Lays `text` out in a frame of `frame`'s size with `font`, the way the text layer does, and
/// returns one piece per term per line. No terms or no lines give no pieces. `right` is true for a
/// text layer aligned right: each line then ends at the frame's right edge, not starts at its left.
pub fn pieces(text: &str, spans: &[Span], font: &NSFont, frame: Rect, right: bool) -> Vec<Piece> {
    if spans.is_empty() || text.is_empty() || frame.2 <= 0.0 || frame.3 <= 0.0 { return Vec::new(); }
    let units: Vec<u16> = text.encode_utf16().collect();
    autoreleasepool(|_| {
        let ct = laid_out(text, font, frame.2, frame.3);
        let lines = unsafe { ct.lines() };
        let n = lines.count().max(0) as usize;
        if n == 0 { return Vec::new(); }
        let mut origins = vec![CGPoint::new(0.0, 0.0); n];
        unsafe { ct.line_origins(CFRange { location: 0, length: 0 }, NonNull::new(origins.as_mut_ptr()).unwrap()) };
        let mut out = Vec::new();
        // The text layer stacks lines by ascent plus descent, with no extra line gap, so the
        // baselines come from that sum, not from Core Text's own line origins.
        let mut top = frame.1;
        for (i, origin) in origins.iter().enumerate() {
            let line: &CTLine = unsafe { &*(lines.value_at_index(i as isize) as *const CTLine) };
            let range = unsafe { line.string_range() };
            let (from, to) = (range.location.max(0) as usize, (range.location + range.length).max(0) as usize);
            let (mut ascent, mut descent) = (0.0, 0.0);
            let width = unsafe { line.typographic_bounds(&mut ascent, &mut descent, std::ptr::null_mut()) };
            let shift = if right { (frame.2 - (width - unsafe { line.trailing_whitespace_width() })).max(0.0) } else { 0.0 };
            let baseline = top + ascent;
            top += ascent + descent;
            for (k, span) in spans.iter().enumerate() {
                let (mut a, mut b) = (span.utf16.0.max(from), span.utf16.1.min(to).min(units.len()));
                while a < b && blank(units[a]) { a += 1; }
                while b > a && blank(units[b - 1]) { b -= 1; }
                if a >= b { continue; }
                let x0 = unsafe { line.offset_for_string_index(a as isize, std::ptr::null_mut()) };
                let x1 = unsafe { line.offset_for_string_index(b as isize, std::ptr::null_mut()) };
                let x = frame.0 + origin.x + shift + x0;
                let (i0, i1) = ink_edges(&units[a..b], font);
                let ink = if i1 > i0 { (x + i0, x + i1) } else { (x, x + x1 - x0) };
                let area = (x, baseline - ascent, x1 - x0, ascent + descent);
                out.push(Piece { term: span.term, span: k, area, ink, line_y: baseline + UNDER_BASELINE, baseline });
            }
        }
        out
    })
}

/// True when every character of `text` fits in a `w` x `h` frame with `font`: nothing cut off.
pub fn fits(text: &str, font: &NSFont, w: f64, h: f64) -> bool {
    if text.is_empty() { return true; }
    autoreleasepool(|_| {
        let ct = laid_out(text, font, w, h);
        unsafe { ct.visible_string_range() }.length as usize >= text.encode_utf16().count()
    })
}

/// One dotted underline layer for every piece of one bubble: dots one device pixel tall.
pub fn layer(parent: &CALayer, pieces: &[Piece], ink: Gray, scale: f64) -> Option<Retained<CAShapeLayer>> {
    if pieces.is_empty() { return None; }
    let path = CGMutablePath::new();
    let px = 1.0 / scale.max(1.0);
    for piece in pieces {
        // One device pixel row, so the line stays crisp.
        let y = (piece.line_y * scale).floor() / scale;
        // Both ends on device pixels too, so the first and last dot cover the ink's edge pixels.
        let (x0, x1) = ((piece.ink.0 * scale).floor() / scale, (piece.ink.1 * scale).ceil() / scale);
        let w = x1 - x0;
        let n = ((w + DOT_GAP) / (DOT_W + DOT_GAP)).floor().max(1.0) as usize;
        let step = if n > 1 { (w - DOT_W) / (n - 1) as f64 } else { 0.0 };
        for i in 0..n {
            let at = ((x0 + step * i as f64) * scale).round() / scale;
            let dot = CGRect::new(CGPoint::new(at, y), CGSize::new(DOT_W.min(w), px));
            unsafe { CGMutablePath::add_rect(Some(&path), std::ptr::null(), dot) };
        }
    }
    let line = CAShapeLayer::new();
    line.setFillColor(Some(&cg(ink)));
    line.setStrokeColor(None);
    line.setContentsScale(scale);
    let as_path: &CGPath = &path;
    line.setPath(Some(as_path));
    named(&line, "term-underline");
    parent.addSublayer(&line);
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::term_hints::term_spans::find;

    /// AC-003: words at the right end of a row get their line and hover spot under them.
    #[test]
    fn a_line_for_right_side_words_starts_under_the_words() {
        let text = "Open the Seal";
        let font = NSFont::systemFontOfSize_weight(12.0, 0.0);
        let frame = (10.0, 5.0, 300.0, 20.0);
        let spans = find(text);
        assert_eq!(spans.len(), 1);
        let left = pieces(text, &spans, &font, frame, false);
        let right = pieces(text, &spans, &font, frame, true);
        let edge = frame.0 + frame.2;
        let (l, r) = (left[0], right[0]);
        assert!(l.area.0 + l.area.2 < edge - 100.0, "left-aligned words end near the left");
        assert!((r.area.0 + r.area.2 - edge).abs() < 1.5, "right-aligned words end at the right edge: {:?}", r.area);
        assert!(r.ink.0 > l.ink.0 + 100.0 && r.ink.1 <= edge + 1.0 && r.ink.1 > edge - 4.0, "the line sits under them: {:?}", r.ink);
        assert!((r.area.2 - l.area.2).abs() < 0.01, "the same width");
    }
}
