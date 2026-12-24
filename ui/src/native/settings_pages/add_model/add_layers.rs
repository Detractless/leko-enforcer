//! Draws the parts a download adds to a model row: the ring that fills with the percent, and the
//! small text beside the mark (the percent, a failure hint or, on the Add model page, the size).
//! Every part is neutral gray, taken from the palette's muted level.

use crate::native::model_strip::strip_sizes::{name_width, ICON_GAP, NAME_PT, ROW_H};
use crate::native::palette::Palette;
use crate::native::pill_layers::{as_path, cg, line_text, rect, round_stroke, set_text};
use crate::native::settings_pages::state_icons::ICON_BOX;
use objc2::rc::Retained;
use objc2_app_kit::NSFont;
use objc2_core_graphics::CGMutablePath;
use objc2_quartz_core::{CALayer, CAShapeLayer, CATextLayer};

const RING_R: f64 = 6.0;
const TEXT_H: f64 = 16.0;

/// The ring (a faint track and the arc over it) and the text beside the mark of one row.
pub struct RowExtra {
    side: Retained<CATextLayer>,
    track: Retained<CAShapeLayer>,
    arc: Retained<CAShapeLayer>,
}

impl RowExtra {
    pub fn new(group: &CALayer, scale: f64) -> RowExtra {
        let side = line_text(group, &NSFont::systemFontOfSize_weight(NAME_PT - 1.0, 0.0), scale, true);
        let (track, arc) = (round_stroke(group, 1.5), round_stroke(group, 1.5));
        track.setOpacity(0.3);
        RowExtra { side, track, arc }
    }

    /// Shows `text` to the left of the mark box that starts at `mark_x`, and the ring at `percent`
    /// in that box (none: no ring).
    pub fn set(&self, text: &str, percent: Option<u8>, p: &Palette, mark_x: f64) {
        let width = name_width(text) + 2.0;
        self.side.setFrame(rect(mark_x - ICON_GAP - width, (ROW_H - TEXT_H) / 2.0, width, TEXT_H));
        set_text(&self.side, text);
        self.side.setForegroundColor(Some(&cg(p.muted)));
        let frame = rect(mark_x, (ROW_H - ICON_BOX) / 2.0, ICON_BOX, ICON_BOX);
        let c = ICON_BOX / 2.0;
        for (layer, end) in [(&self.track, 1.0), (&self.arc, percent.map_or(0.0, |v| f64::from(v.min(100)) / 100.0))] {
            layer.setHidden(percent.is_none() || end <= 0.0);
            layer.setFrame(frame);
            layer.setStrokeColor(Some(&cg(p.muted)));
            let path = CGMutablePath::new();
            let top = -std::f64::consts::FRAC_PI_2;
            // A full turn is drawn as a circle; a part of it as an arc from the top.
            let to = if end >= 1.0 { top + std::f64::consts::TAU - 0.001 } else { top + std::f64::consts::TAU * end };
            unsafe { CGMutablePath::add_arc(Some(&path), std::ptr::null(), c, c, RING_R, top, to, false) };
            layer.setPath(Some(as_path(&path)));
        }
    }
}
