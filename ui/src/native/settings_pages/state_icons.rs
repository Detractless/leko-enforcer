//! The small stroked pictures on the Settings page, read from `assets/state-icons/*.svg` with
//! the same path reader the model icons use. Each is a line drawing in a 16 pt box, drawn
//! with round ends and no fill, in the color the caller gives.

use crate::native::pill_layers::{as_path, rect};
use crate::native::robot_art::path_data::parse_path;
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{CGColor, CGMutablePath};
use objc2_quartz_core::CAShapeLayer;

/// The icon box: a 16 pt square.
pub const ICON_BOX: f64 = 16.0;
/// The stroke's thickness.
pub const STROKE: f64 = 1.5;

const EXIT: &str = include_str!("../../../assets/state-icons/exit.svg");

/// The path data inside the drawing's `d="..."`.
fn path_data(svg: &str) -> Option<&str> {
    let from = svg.find(" d=\"")? + 4;
    svg[from..].find('"').map(|len| &svg[from..from + len])
}

/// The outline of the Exit icon in its 16 pt box. A drawing that cannot be read gives an empty
/// outline, so the row shows no icon instead of a crash.
fn exit_outline() -> CFRetained<CGMutablePath> {
    thread_local! { static OUTLINE: CFRetained<CGMutablePath> = path_data(EXIT).and_then(|d| parse_path(d).ok()).unwrap_or_else(CGMutablePath::new); }
    OUTLINE.with(|o| o.clone())
}

/// Puts the Exit icon on `layer` with its left edge at `x`, centered on `center_y`, stroked in `color`.
pub fn set_exit_icon(layer: &CAShapeLayer, color: &CGColor, x: f64, center_y: f64) {
    layer.setFrame(rect(x, center_y - ICON_BOX / 2.0, ICON_BOX, ICON_BOX));
    layer.setPath(Some(as_path(&exit_outline())));
    layer.setStrokeColor(Some(color));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::robot_art::path_data::bounds;

    #[test]
    fn the_exit_drawing_is_read_and_sits_inside_its_box() {
        assert!(path_data(EXIT).is_some_and(|d| d.starts_with('M')));
        let (x, y, w, h) = bounds(as_path(&exit_outline()));
        assert!(w > 8.0 && h > 8.0, "a door and an arrow: {w} by {h}");
        assert!(x >= 0.0 && y >= 0.0 && x + w <= ICON_BOX && y + h <= ICON_BOX, "inside the box: {x} {y} {w} {h}");
        assert_eq!(path_data("<svg></svg>"), None);
    }
}
