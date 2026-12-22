//! The state behind the message bar's top strip: which part the pointer is over, the mute
//! choice and the open list. The column has no floating capsule; it keeps a 6 pt top margin.

use crate::native::model_strip::strip_lists::StripLists;
use crate::native::model_strip::strip_sizes::{list_extra, STRIP_H};

/// The column's width; a test below pins it to the one the layers use.
#[cfg(test)]
const CARD_W: f64 = crate::corner_column::COLUMN_W;

/// The space above the thread, where the capsule used to float.
pub const TOP_MARGIN: f64 = 6.0;

/// How long a list takes to open or fold.
pub const LIST_MS: f64 = 200.0;
/// The frame period while a list opens or folds.
pub const LIST_FRAME_MS: f64 = 16.0;

/// The drawn height of the list while it eases toward the real one. The app steps it once per
/// redraw; where nothing steps it, the list is drawn at its real height at once.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ListMotion {
    from: f64,
    to: f64,
    start: f64,
    at: f64,
    moving: bool,
    /// How many redraws the last opening or folding took.
    pub steps: u32,
}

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
    pub motion: ListMotion,
}

impl CornerMenu {
    /// The menu's one row as (label, dimmed).
    pub fn rows(&self) -> [(&'static str, bool); 1] {
        [("Mute voice", false)]
    }

    pub fn is_open(&self) -> bool { self.lists.is_open() }

    /// How many rows the open list has, if one is open.
    pub fn rows_open(&self) -> Option<usize> { self.lists.open_rows() }

    /// The height the open list adds once it stands still.
    fn list_h(&self) -> f64 { list_extra(self.rows_open().unwrap_or(0)) }

    /// The strip's height plus the list as drawn right now: what sits above the typing line.
    pub fn top_h(&self) -> f64 { STRIP_H + if self.motion.moving { self.motion.at } else { self.list_h() } }

    /// Moves the drawn list height to `now`. A list that opened, folded or changed since the
    /// last step starts from where it is drawn, fast at first and slowing to a stop.
    pub fn step(&mut self, now: f64) {
        let want = self.list_h();
        let m = &mut self.motion;
        if want != m.to { *m = ListMotion { from: m.at, to: want, start: now, at: m.at, moving: true, steps: 0 }; }
        if !m.moving { return; }
        let t = ((now - m.start) / LIST_MS).clamp(0.0, 1.0);
        // Whole points, so the text in the bar stays sharp on the way.
        m.at = (m.from + (m.to - m.from) * (1.0 - (1.0 - t).powi(3))).round();
        m.steps += 1;
        if t >= 1.0 { m.at = m.to; m.moving = false; }
    }

    /// True while the list still opens or folds.
    pub fn moving(&self) -> bool { self.motion.moving }

    pub fn close(&mut self) { self.lists.fold(); self.hot = Hot::None; }

    /// A conversation ended: the list folds at once, but the mute and model choices stay.
    pub fn reset(&mut self) { self.close(); self.motion = ListMotion::default(); }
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

    use crate::native::model_strip::strip_lists::Open;

    /// The 13 top heights seen when the list is stepped every 16 ms from `start`, the last at 200 ms.
    fn run(m: &mut CornerMenu, start: f64) -> Vec<f64> {
        (0..=12).map(|i| { m.step(start + if i == 12 { LIST_MS } else { i as f64 * LIST_FRAME_MS }); m.top_h() }).collect()
    }

    #[test]
    fn a_list_opens_and_folds_softly_in_two_hundred_ms_and_then_stands_still() {
        let mut m = CornerMenu::default();
        assert_eq!((m.top_h(), m.moving()), (28.0, false));
        m.lists.toggle(Open::Models);
        assert_eq!(m.top_h(), 127.0, "where nothing steps it, the list is at full height at once");
        let up = run(&mut m, 1000.0);
        assert_eq!((up[0], up[12]), (28.0, 127.0), "it starts folded and lands exactly on the full height");
        assert!(up.windows(2).all(|w| w[1] >= w[0]) && up.iter().all(|h| *h <= 127.0), "never backwards, never past: {up:?}");
        assert!(up[6] > 28.0 + 99.0 * 0.8, "fast at first: {} at 96 ms", up[6]);
        assert!(!m.moving(), "nothing is left running");
        assert_eq!(m.motion.steps, 13);
        m.step(5000.0);
        assert_eq!((m.top_h(), m.moving()), (127.0, false), "a later redraw changes nothing");
        m.close();
        let down = run(&mut m, 6000.0);
        assert_eq!((down[0], down[12]), (127.0, 28.0));
        assert!(down.windows(2).all(|w| w[1] <= w[0]) && !m.moving(), "it folds the same way: {down:?}");
        // The app wakes every 16 ms only while the list moves.
        let mut ctrl = crate::native::controller::Controller::new(false);
        ctrl.thread.menu.lists.toggle(Open::Menu);
        ctrl.thread.menu.step(0.0);
        assert_eq!(crate::native::next_wake(&ctrl, 0.0), Some(LIST_FRAME_MS));
        ctrl.thread.menu.step(LIST_MS);
        assert_eq!(crate::native::next_wake(&ctrl, LIST_MS), None, "no timer is left once it stands still");
    }

    #[test]
    fn one_list_to_the_other_glides_between_their_heights_and_a_click_midway_turns_around() {
        let mut m = CornerMenu::default();
        m.lists.toggle(Open::Models);
        run(&mut m, 0.0);
        m.lists.toggle(Open::Menu);
        let swap = run(&mut m, 1000.0);
        assert_eq!((swap[0], swap[12]), (127.0, 67.0));
        assert!(swap.iter().all(|h| *h >= 67.0), "it never folds to nothing on the way: {swap:?}");
        // Folding, then the dots are clicked again 48 ms in: it turns around from where it is.
        m.close();
        m.step(2000.0);
        m.step(2048.0);
        let mid = m.top_h();
        assert!(mid > 28.0 && mid < 67.0, "partly folded: {mid}");
        m.lists.toggle(Open::Menu);
        let back = run(&mut m, 2064.0);
        assert_eq!((back[0], back[12]), (mid, 67.0), "no jump at the turn");
        assert!(!m.moving());
        // The conversation ends with a list open: it is gone at once, with nothing left to step.
        m.lists.toggle(Open::Models);
        m.step(3000.0);
        m.reset();
        assert_eq!((m.top_h(), m.moving()), (28.0, false));
        m.step(3016.0);
        assert!(!m.moving());
    }

    #[test]
    fn the_one_row_reads_mute_voice_and_follows_the_settings() {
        let mut m = CornerMenu::default();
        assert_eq!(m.rows().map(|r| r.0), ["Mute voice"]);
        m.muted = true;
        assert_eq!(m.rows().map(|r| r.0), ["Mute voice"], "the name stays; the strip shows the on or off state");
    }
}
