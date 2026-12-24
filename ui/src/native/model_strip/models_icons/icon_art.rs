//! The model icons: each drawing is read once, scaled into the square icon box and put on a shape
//! layer, in its own color for Claude and Gemini and in the ink for the bolt and the Codex knot.

use crate::native::model_strip::strip_lists::Icon;
use crate::native::model_strip::strip_sizes::ICON_W;
use crate::native::palette::Palette;
use crate::native::pill_layers::{as_path, cg, rect};
use crate::native::icon_paths::path_data::{bounds, parse_path};
use objc2_core_foundation::{CFRetained, CGAffineTransform};
use objc2_core_graphics::{CGColor, CGMutablePath};
use objc2_quartz_core::{kCAFillRuleEvenOdd, kCAFillRuleNonZero, CAShapeLayer};

pub const ICONS: [Icon; 4] = [Icon::Bolt, Icon::Claude, Icon::Gemini, Icon::Codex];

/// The drawing an icon is read from: Instant's bolt and the marks of Claude, Gemini and Codex.
fn drawing(icon: Icon) -> &'static str {
    match icon {
        Icon::Bolt => include_str!("../../../../assets/model-icons/instant.svg"),
        Icon::Claude => include_str!("../../../../assets/model-icons/claude.svg"),
        Icon::Gemini => include_str!("../../../../assets/model-icons/gemini.svg"),
        Icon::Codex => include_str!("../../../../assets/model-icons/codex.svg"),
        Icon::Cube => include_str!("../../../../assets/model-icons/cube.svg"),
    }
}

/// The text of attribute `name` in a drawing, such as its path data or its fill.
fn attr<'a>(svg: &'a str, name: &str) -> Option<&'a str> {
    let from = svg.find(&format!(" {name}=\""))? + name.len() + 3;
    svg[from..].find('"').map(|len| &svg[from..from + len])
}

/// The mark's own color as red, green and blue from 0 to 1; `None` means it takes the ink.
pub fn tint(icon: Icon) -> Option<[f64; 3]> {
    let hex = attr(drawing(icon), "fill")?.strip_prefix('#').filter(|h| h.len() == 6)?;
    let part = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok().map(|v| v as f64 / 255.0);
    Some([part(0)?, part(2)?, part(4)?])
}

/// True when the drawing's holes are cut with the even-odd rule.
pub fn even_odd(icon: Icon) -> bool { attr(drawing(icon), "fill-rule") == Some("evenodd") }

/// The outline scaled to fit the square icon box and centered in it. A drawing that cannot be
/// read gives an empty outline, so the row shows no icon instead of a crash.
fn fitted(icon: Icon) -> CFRetained<CGMutablePath> {
    let out = CGMutablePath::new();
    let Some(src) = attr(drawing(icon), "d").and_then(|d| parse_path(d).ok()) else { return out };
    let (x, y, w, h) = bounds(as_path(&src));
    if w <= 0.0 || h <= 0.0 { return out; }
    let s = (ICON_W / w).min(ICON_W / h);
    let t = CGAffineTransform { a: s, b: 0.0, c: 0.0, d: s, tx: (ICON_W - w * s) / 2.0 - x * s, ty: (ICON_W - h * s) / 2.0 - y * s };
    unsafe { CGMutablePath::add_path(Some(&out), &t, Some(as_path(&src))) };
    out
}

/// Every drawing, the cube of an added model last.
const DRAWN: [Icon; 5] = [Icon::Bolt, Icon::Claude, Icon::Gemini, Icon::Codex, Icon::Cube];

thread_local! {
    /// Each drawing is read once per run.
    static OUTLINES: [CFRetained<CGMutablePath>; 5] = DRAWN.map(fitted);
}

pub fn outline(icon: Icon) -> CFRetained<CGMutablePath> {
    OUTLINES.with(|all| all[DRAWN.iter().position(|i| *i == icon).unwrap_or(0)].clone())
}

/// Puts `icon` on `layer` with its left edge at `x`, centered on `center_y`: a mark in its own
/// color, the bolt and the Codex knot in the ink.
pub fn set_icon(layer: &CAShapeLayer, icon: Icon, p: &Palette, x: f64, center_y: f64) {
    layer.setFrame(rect(x, center_y - ICON_W / 2.0, ICON_W, ICON_W));
    layer.setPath(Some(as_path(&outline(icon))));
    layer.setFillRule(unsafe { if even_odd(icon) { kCAFillRuleEvenOdd } else { kCAFillRuleNonZero } });
    let color = match tint(icon) { Some([r, g, b]) => CGColor::new_srgb(r, g, b, 1.0), None => cg(p.ink) };
    layer.setFillColor(Some(&color));
}
