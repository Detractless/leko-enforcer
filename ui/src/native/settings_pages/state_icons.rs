//! The small stroked pictures on the Settings page, read from `assets/state-icons/*.svg` with
//! the same path reader the model icons use. Each is a line drawing in a 16 pt box, drawn
//! with round ends and no fill, in the color the caller gives.

use crate::native::pill_layers::{as_path, rect};
use crate::native::icon_paths::path_data::parse_path;
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{CGColor, CGMutablePath};
use objc2_quartz_core::CAShapeLayer;

/// The icon box: a 16 pt square.
pub const ICON_BOX: f64 = 16.0;
/// The stroke's thickness.
pub const STROKE: f64 = 1.5;

const EXIT: &str = include_str!("../../../assets/state-icons/exit.svg");

/// The pictures: Exit, the download and connect marks, the row's arrow and the back arrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph { Exit, Download, Connect, RowArrow, Back, Plus, Info, Remove, Folder }

const GLYPHS: [Glyph; 9] = [Glyph::Exit, Glyph::Download, Glyph::Connect, Glyph::RowArrow, Glyph::Back, Glyph::Plus, Glyph::Info, Glyph::Remove, Glyph::Folder];

impl Glyph {
    fn svg(self) -> &'static str {
        match self {
            Glyph::Exit => EXIT,
            Glyph::Download => include_str!("../../../assets/state-icons/download.svg"),
            Glyph::Connect => include_str!("../../../assets/state-icons/connect.svg"),
            Glyph::RowArrow => include_str!("../../../assets/state-icons/row-arrow.svg"),
            Glyph::Back => include_str!("../../../assets/state-icons/back-arrow.svg"),
            Glyph::Plus => include_str!("../../../assets/state-icons/plus.svg"),
            Glyph::Info => include_str!("../../../assets/state-icons/info.svg"),
            Glyph::Remove => include_str!("../../../assets/state-icons/remove.svg"),
            Glyph::Folder => include_str!("../../../assets/form-icons/folder.svg"),
        }
    }

    /// The picture's box: 16 by 16, or the arrow's own size.
    pub fn size(self) -> (f64, f64) {
        match self { Glyph::RowArrow => (5.0, 9.0), Glyph::Back => (super::page_sizes::BACK_W, 10.0), _ => (ICON_BOX, ICON_BOX) }
    }
}

/// The path data inside the drawing's `d="..."`.
fn path_data(svg: &str) -> Option<&str> {
    let from = svg.find(" d=\"")? + 4;
    svg[from..].find('"').map(|len| &svg[from..from + len])
}

/// The outline of `glyph` in its box. A drawing that cannot be read gives an empty outline, so
/// the row shows no icon instead of a crash.
pub fn outline_of(glyph: Glyph) -> CFRetained<CGMutablePath> {
    thread_local! { static OUTLINES: Vec<CFRetained<CGMutablePath>> = GLYPHS.iter().map(|g| path_data(g.svg()).and_then(|d| parse_path(d).ok()).unwrap_or_else(CGMutablePath::new)).collect(); }
    OUTLINES.with(|all| all[GLYPHS.iter().position(|g| *g == glyph).unwrap_or(0)].clone())
}

/// Puts `glyph` on `layer` with its left edge at `x`, centered on `center_y`, stroked in `color`.
pub fn set_glyph(layer: &CAShapeLayer, glyph: Glyph, color: &CGColor, x: f64, center_y: f64) {
    let (w, h) = glyph.size();
    layer.setFrame(rect(x, center_y - h / 2.0, w, h));
    layer.setPath(Some(as_path(&outline_of(glyph))));
    layer.setStrokeColor(Some(color));
}

/// Puts the Exit icon on `layer` with its left edge at `x`, centered on `center_y`, stroked in `color`.
pub fn set_exit_icon(layer: &CAShapeLayer, color: &CGColor, x: f64, center_y: f64) { set_glyph(layer, Glyph::Exit, color, x, center_y) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::icon_paths::path_data::bounds;

    #[test]
    fn the_exit_drawing_is_read_and_sits_inside_its_box() {
        assert!(path_data(EXIT).is_some_and(|d| d.starts_with('M')));
        let (x, y, w, h) = bounds(as_path(&outline_of(Glyph::Exit)));
        assert!(w > 8.0 && h > 8.0, "a door and an arrow: {w} by {h}");
        assert!(x >= 0.0 && y >= 0.0 && x + w <= ICON_BOX && y + h <= ICON_BOX, "inside the box: {x} {y} {w} {h}");
        assert_eq!(path_data("<svg></svg>"), None);
    }

    #[test]
    fn every_page_picture_is_read_and_sits_inside_its_own_box() {
        for g in GLYPHS {
            let (x, y, w, h) = bounds(as_path(&outline_of(g)));
            let (bw, bh) = g.size();
            assert!(w > 3.0 && h > 3.0, "{g:?} has a drawing: {w} by {h}");
            assert!(x >= 0.0 && y >= 0.0 && x + w <= bw + 0.01 && y + h <= bh + 0.01, "{g:?} inside {bw} by {bh}: {x} {y} {w} {h}");
        }
    }
}
