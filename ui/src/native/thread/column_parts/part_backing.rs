//! The solid backing of each part of the chat column. With no box behind the thread, every
//! part that holds text or a control draws its own fully solid color, so nothing is read
//! straight off the screen behind. Drawing code asks here and never picks a fill itself.

use crate::native::palette::{laid_over, Gray, Palette};

/// A part of the column that sits on its own backing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    UserBubble,
    ReplyBubble,
    Table,
    ThumbsRow,
    Chip,
    MessageBar,
    Capsule,
}

pub const PARTS: [Part; 7] = [Part::UserBubble, Part::ReplyBubble, Part::Table, Part::ThumbsRow, Part::Chip, Part::MessageBar, Part::Capsule];

/// Corner radius of the table backing, of the thumbs row and of a one line message bar.
pub const TABLE_RADIUS: f64 = 10.5;
pub const THUMBS_RADIUS: f64 = 11.0;
pub const BAR_RADIUS: f64 = 20.0;

/// A gray that is see-through is laid over the palette's fill, so the answer is always solid.
fn solid(gray: Gray, p: &Palette) -> Gray {
    if gray.alpha < 1.0 { laid_over(gray, p.fill) } else { gray }
}

/// The color drawn behind a part at rest.
pub fn backing(part: Part, p: &Palette) -> Gray {
    let gray = match part {
        Part::UserBubble => p.user_bubble,
        Part::ReplyBubble | Part::Table | Part::ThumbsRow | Part::Chip => p.bot_bubble,
        // The message bar keeps the gray it had inside the card: a touch lighter than the fill.
        Part::MessageBar if p.fill.level < 0.5 => Gray { level: 0x16 as f64 / 255.0, alpha: 1.0 },
        Part::MessageBar => p.hover,
        Part::Capsule => p.fill,
    };
    solid(gray, p)
}

/// The color behind a part while the pointer is on it: the hover tint laid over its backing.
pub fn lit_backing(part: Part, p: &Palette) -> Gray {
    laid_over(p.close_hover_bg, backing(part, p))
}

/// Places a backing shape: the layer's frame is the part's rectangle and its outline fills
/// it. With a hairline edge the outline sits half a point inside, so the line lands on
/// whole pixels.
#[cfg(target_os = "macos")]
pub fn set_box(s: &objc2_quartz_core::CAShapeLayer, (x, y, w, h): (f64, f64, f64, f64), radii: [f64; 4], edged: bool) {
    use crate::native::pill_layers::{as_path, rect, rounded_path};
    let i = if edged { 0.5 } else { 0.0 };
    s.setFrame(rect(x, y, w, h));
    s.setPath(Some(as_path(&rounded_path(i, i, (w - 2.0 * i).max(0.0), (h - 2.0 * i).max(0.0), radii))));
}

/// A rounded shape filled with a part's solid backing, with an optional hairline edge.
#[cfg(target_os = "macos")]
pub fn solid_shape(parent: &objc2_quartz_core::CALayer, area: (f64, f64, f64, f64), radii: [f64; 4], fill: Gray, edge: Option<Gray>, name: &str) -> objc2::rc::Retained<objc2_quartz_core::CAShapeLayer> {
    use crate::native::pill_layers::{cg, named, shape};
    let s = shape(parent);
    set_box(&s, area, radii, edge.is_some());
    s.setFillColor(Some(&cg(fill)));
    match edge { Some(e) => s.setStrokeColor(Some(&cg(e))), None => s.setLineWidth(0.0) }
    named(&s, name);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::palette::{DARK, LIGHT};

    #[test]
    fn every_part_of_the_column_has_a_fully_solid_backing() {
        // A palette whose bubble grays are see-through, as they were inside the old card.
        let see_through = Palette { user_bubble: Gray { level: 1.0, alpha: 0.08 }, bot_bubble: Gray { level: 1.0, alpha: 0.04 }, ..DARK };
        for p in [&DARK, &LIGHT, &see_through] {
            for part in PARTS {
                assert_eq!(backing(part, p).alpha, 1.0, "{part:?} is see-through at rest");
                assert_eq!(lit_backing(part, p).alpha, 1.0, "{part:?} is see-through under the pointer");
                assert_eq!(backing(part, p).level < 0.5, p.fill.level < 0.5, "{part:?} follows the theme");
            }
        }
        // The files that draw each part ask for its backing here.
        let drawn = [
            (include_str!("../bubble_layers.rs"), vec!["Part::UserBubble", "Part::ReplyBubble", "Part::Table"]),
            (include_str!("../reply_thumbs/thumb_row.rs"), vec!["Part::ThumbsRow"]),
            (include_str!("../../footer/footer_layers.rs"), vec!["Part::Chip", "Part::MessageBar"]),
            (include_str!("../corner_capsule.rs"), vec!["Part::Capsule"]),
        ];
        for (source, parts) in drawn {
            for part in parts {
                assert!(source.contains(&format!("backing({part}")), "{part} is drawn without its solid backing");
            }
        }
    }
}
