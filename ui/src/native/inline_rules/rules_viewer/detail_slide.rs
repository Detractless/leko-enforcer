//! The slide between a rule's description and its details on the Rules Viewer card. The chevron
//! flips the wanted view; the screen's picture tick steps the move once per picture for `SLIDE_MS`
//! and the redraws stop when it lands. With Reduce Motion on, the views change at once and nothing
//! is left running. Pure state: the layout reads `progress()`.

use crate::native::inline_rules::{Hit, RuleViews, View};

/// How long the description takes to slide out and the details to slide in, as the bar's moves do.
pub const SLIDE_MS: f64 = 200.0;

/// Whether the Mac asks for less motion (System Settings, Accessibility, Display).
#[cfg(all(not(test), target_os = "macos"))]
pub fn reduce_motion() -> bool {
    // NSWorkspace.accessibilityDisplayShouldReduceMotion, sent by name: the crate feature for it is off.
    let workspace = objc2_app_kit::NSWorkspace::sharedWorkspace();
    let on: objc2::runtime::Bool = unsafe { objc2::msg_send![&*workspace, accessibilityDisplayShouldReduceMotion] };
    on.as_bool()
}

#[cfg(all(not(test), not(target_os = "macos")))]
pub fn reduce_motion() -> bool { false }

#[cfg(test)]
thread_local! { static PRETEND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

/// Test only: what the Mac says about Reduce Motion on this thread.
#[cfg(test)]
pub fn pretend_reduce(on: bool) { PRETEND.with(|p| p.set(on)); }

#[cfg(test)]
pub fn reduce_motion() -> bool { PRETEND.with(|p| p.get()) }

/// Which view the card wants and how far across the move is drawn: 0 is the description, 1 the details.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slide {
    to_details: bool,
    from: f64,
    at: f64,
    start: Option<f64>,
    moving: bool,
}

impl Slide {
    /// The chevron: the other view is wanted. With `reduce` it is shown at once.
    pub fn flip(&mut self, reduce: bool) {
        self.to_details = !self.to_details;
        let goal = if self.to_details { 1.0 } else { 0.0 };
        if reduce { (self.at, self.moving, self.start) = (goal, false, None); } else { (self.from, self.moving, self.start) = (self.at, true, None); }
    }

    /// Steps the move to `now`. True when the picture changed. The first step after a flip is its start.
    pub fn step(&mut self, now: f64) -> bool {
        if !self.moving { return false; }
        let start = *self.start.get_or_insert(now);
        let t = ((now - start) / SLIDE_MS).clamp(0.0, 1.0);
        let goal = if self.to_details { 1.0 } else { 0.0 };
        self.at = self.from + (goal - self.from) * (1.0 - (1.0 - t).powi(3));
        if t >= 1.0 { (self.at, self.moving) = (goal, false); }
        true
    }

    /// True while the move runs, so the screen keeps asking for pictures.
    pub fn moving(&self) -> bool { self.moving }

    /// How far across the card is drawn, from 0 (description) to 1 (details).
    pub fn progress(&self) -> f64 { self.at }

    /// True when the details are the view wanted, however far the move has come.
    pub fn wants_details(&self) -> bool { self.to_details }

    /// True when the details stand still and whole: the "+20" count can be tapped.
    pub fn at_details(&self) -> bool { !self.moving && self.at >= 1.0 }
}

impl RuleViews {
    /// One step of the slide for the picture shown at `now`; the card redraws when it changed.
    pub fn step_slide(&mut self, now: f64) {
        if let View::Viewer(v) = &mut self.view {
            if v.slide.step(now) { self.rev += 1; }
        }
    }

    /// Picture probes only: the slide as it stands `ms` after a chevron tap, however often it is drawn.
    pub fn slide_probe(&mut self, now: f64, ms: f64) {
        if let View::Viewer(v) = &mut self.view {
            v.slide = Slide::default();
            v.slide.flip(false);
            v.slide.step(now);
            v.slide.step(now + ms);
            self.rev += 1;
        }
    }

    /// The arrow keys work the chevron while no search is typing and no list of names is open:
    /// right goes on to the details, left back to the description. True when the key was used.
    pub fn chevron_key(&mut self, right: bool) -> bool {
        let (query, free) = (self.query.clone(), !self.searching && self.names_open.is_none());
        let View::Viewer(v) = &mut self.view else { return false };
        let Some(i) = v.current(&query).filter(|_| free && v.slide.wants_details() != right) else { return false };
        v.click(Hit::Chevron(i));
        self.rev += 1;
        true
    }

    /// True while the slide runs.
    pub fn slide_moving(&self) -> bool { matches!(&self.view, View::Viewer(v) if v.slide.moving()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::inline_rules::card_shell::shell_layout::{fake, Piece, Scene};
    use crate::native::inline_rules::{Act, Hit};
    use serde_json::json;

    fn table() -> serde_json::Value {
        let words = "Keeps me off video during work hours, so I can finish what I started before dinner.";
        json!({ "rules_table": { "rows": [
            { "id": "rule-001", "name": "Video", "target": "youtube.com +20", "targets": (0..21).map(|n| format!("site{n}.com")).collect::<Vec<_>>(), "noun": "websites", "schedule": "Weekdays, 9:00 AM to 5:00 PM", "penalty": "Force Close", "seal": "None", "pass": "None", "enabled": true, "description": words, "own": true },
            { "id": "rule-002", "name": "News", "target": "news.com", "schedule": "Always On", "enabled": true, "description": "Closes news.com all the time." } ] } })
    }

    fn x_of(scene: &Scene, word: &str) -> f64 {
        let moving = scene.moving.iter().flat_map(|area| area.pieces.iter());
        scene.pieces.iter().chain(moving).find_map(|p| match p { Piece::Text { r, text, .. } if text.starts_with(word) => Some(r.0), _ => None }).unwrap_or(f64::NAN)
    }

    /// Review 8: while the words slide they live in one area as wide as the card, clipped at its
    /// edge, and at rest there is no such area.
    #[test]
    fn the_sliding_words_live_in_an_area_clipped_at_the_cards_edge() {
        pretend_reduce(false);
        let mut v = RuleViews::default();
        v.from_reply(&table());
        assert!(v.scene(&fake, 14.0).unwrap().moving.is_none(), "nothing is clipped at rest");
        v.click(Hit::Chevron(0));
        v.step_slide(1000.0);
        v.step_slide(1100.0);
        let mid = v.scene(&fake, 14.0).unwrap();
        let area = mid.moving.as_ref().expect("an area that clips");
        assert_eq!((area.view.0, area.view.2), (0.0, 348.0), "as wide as the card, from its edge");
        let words = |s: &str| area.pieces.iter().any(|p| matches!(p, Piece::Text { text, .. } if text.starts_with(s)));
        assert!(words("Keeps me") && words("Schedule"), "both views are inside it");
        assert!(!mid.pieces.iter().any(|p| matches!(p, Piece::Text { text, .. } if text.starts_with("Keeps me") || text.starts_with("Schedule"))), "none outside it");
        assert!(area.pieces.iter().all(|p| !matches!(p, Piece::Text { opacity, .. } if *opacity < 1.0)), "no fade");
        v.step_slide(1400.0);
        assert!(v.scene(&fake, 14.0).unwrap().moving.is_none());
    }

    /// Review 10: right arrow goes on to the details and left arrow back, only on the rules card
    /// with no search typing; any other time the key is left alone.
    #[test]
    fn the_arrow_keys_work_the_chevron() {
        pretend_reduce(true);
        let mut v = RuleViews::default();
        assert!(!v.chevron_key(true), "no card, no key");
        v.from_reply(&table());
        assert!(!v.chevron_key(false), "left does nothing on the description");
        let rev = v.rev;
        assert!(v.chevron_key(true) && v.rev > rev);
        assert!(x_of(&v.scene(&fake, 14.0).unwrap(), "Schedule") == 14.0, "the details show");
        assert!(!v.chevron_key(true), "right does nothing on the details");
        assert!(v.chevron_key(false));
        assert!(x_of(&v.scene(&fake, 14.0).unwrap(), "Schedule").is_nan(), "back to the description");
        v.click(Hit::Search);
        assert!(!v.chevron_key(true), "while a search types the arrows stay with the box");
        pretend_reduce(false);
    }

    /// AC-002: the chevron slides the description right and the details in from the left, and back,
    /// and the card keeps one height the whole way.
    #[test]
    fn the_chevron_slides_the_description_right_and_back_at_one_height() {
        pretend_reduce(false);
        let mut v = RuleViews::default();
        v.from_reply(&table());
        let first = v.scene(&fake, 14.0).unwrap();
        let rest = x_of(&first, "Keeps me");
        assert!(rest.is_finite() && x_of(&first, "Schedule").is_nan(), "the description shows first");
        assert!(!v.slide_moving());
        assert_eq!(v.click(Hit::Chevron(0)), Act::Redraw);
        assert!(v.slide_moving(), "the move needs pictures");
        v.step_slide(1000.0);
        v.step_slide(1100.0);
        let mid = v.scene(&fake, 14.0).unwrap();
        assert!(x_of(&mid, "Keeps me") > rest + 20.0, "the description has moved right");
        assert!(x_of(&mid, "Schedule") < 14.0 && x_of(&mid, "Schedule") > -348.0, "the details come in from the left");
        assert!(!mid.hits.iter().any(|(_, h)| *h == Hit::Count), "nothing is tapped mid move");
        assert_eq!(mid.h, first.h, "one height");
        v.step_slide(1300.0);
        assert!(!v.slide_moving(), "the pictures stop when it lands");
        let details = v.scene(&fake, 14.0).unwrap();
        assert_eq!((details.h, x_of(&details, "Schedule")), (first.h, 14.0));
        assert!(x_of(&details, "Keeps me").is_nan() || x_of(&details, "Keeps me") >= 348.0);
        assert!(details.hits.iter().any(|(_, h)| *h == Hit::Count), "the count works in the details");
        // The other rule, picked while the details show, keeps the card as tall.
        assert_eq!(v.click(Hit::Row(1)), Act::Leave);
        assert_eq!(v.scene(&fake, 14.0).unwrap().h, first.h, "one height for every rule");
        assert_eq!(v.click(Hit::Row(0)), Act::Leave);
        v.click(Hit::Chevron(0));
        v.step_slide(2000.0);
        v.step_slide(2100.0);
        assert!(x_of(&v.scene(&fake, 14.0).unwrap(), "Schedule") < 14.0, "back: the details leave to the left");
        v.step_slide(2400.0);
        assert!(!v.slide_moving());
        assert_eq!(format!("{:?}", v.scene(&fake, 14.0).unwrap()), format!("{first:?}"), "back where it started");
    }

    /// AC-003: with Reduce Motion the views change at once.
    #[test]
    fn with_reduce_motion_the_views_change_at_once() {
        pretend_reduce(true);
        let mut v = RuleViews::default();
        v.from_reply(&table());
        let first = v.scene(&fake, 14.0).unwrap();
        v.click(Hit::Chevron(0));
        assert!(!v.slide_moving(), "nothing to animate");
        let details = v.scene(&fake, 14.0).unwrap();
        assert_eq!((x_of(&details, "Schedule"), details.h), (14.0, first.h));
        assert!(x_of(&details, "Keeps me").is_nan() || x_of(&details, "Keeps me") >= 348.0, "no description left on the card");
        v.click(Hit::Chevron(0));
        assert!(!v.slide_moving());
        assert_eq!(format!("{:?}", v.scene(&fake, 14.0).unwrap()), format!("{first:?}"));
        pretend_reduce(false);
    }
}
