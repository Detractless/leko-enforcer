//! The state behind the message bar's top strip: which part the pointer is over, the mute
//! choice and the open list. The column has no floating capsule; it keeps a 6 pt top margin.

use crate::native::model_strip::strip_lists::StripLists;
use crate::native::model_strip::strip_sizes::top_height;

/// The column's width; a test below pins it to the one the layers use.
#[cfg(test)]
const CARD_W: f64 = crate::corner_column::COLUMN_W;

/// The space above the thread, where the capsule used to float.
pub const TOP_MARGIN: f64 = 6.0;

/// The part of the strip the pointer is over. The model button is never lit, so it has no entry.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Hot { #[default] None, Menu, Close, Row(usize) }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CornerMenu {
    pub lists: StripLists,
    pub muted: bool,
    pub hot: Hot,
    /// The pointer is somewhere inside the column, as the last redraw saw it.
    pub pointer_in: bool,
}

impl CornerMenu {
    /// The menu's one row as (label, dimmed).
    pub fn rows(&self) -> [(&'static str, bool); 1] {
        [("Mute voice", false)]
    }

    pub fn is_open(&self) -> bool { self.lists.is_open() }

    /// How many rows the open list has, if one is open.
    pub fn rows_open(&self) -> Option<usize> { self.lists.open_rows() }

    /// The strip's height plus any open list: what sits above the typing line.
    pub fn top_h(&self) -> f64 { top_height(self.rows_open()) }

    pub fn close(&mut self) { self.lists.fold(); self.hot = Hot::None; }

    /// A conversation ended: the list folds but the mute and model choices stay.
    pub fn reset(&mut self) { self.close(); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn the_card_width_matches_the_layers() { assert_eq!(CARD_W, crate::native::card_layers::CARD_W); }

    #[test]
    fn the_column_has_no_capsule_and_keeps_a_six_point_top_margin() {
        assert_eq!(TOP_MARGIN, 6.0);
        assert_eq!(CARD_W, 340.0);
        assert!(!std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/native/thread/corner_capsule.rs").exists());
        let layers = include_str!("../card_layers.rs");
        assert!(!layers.contains("CornerCapsule"), "the floating capsule is gone");
        assert!(!include_str!("column_parts/part_backing.rs").contains("Capsule"), "so is its part");
    }

    #[test]
    fn the_one_row_reads_mute_voice_and_follows_the_settings() {
        let mut m = CornerMenu::default();
        assert_eq!(m.rows().map(|r| r.0), ["Mute voice"]);
        m.muted = true;
        assert_eq!(m.rows().map(|r| r.0), ["Mute voice"], "the name stays; the strip shows the on or off state");
    }
}
