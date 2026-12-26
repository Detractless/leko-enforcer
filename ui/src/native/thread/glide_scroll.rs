//! The eased glide of the thread's scroll position toward the newest message. Pure, on a
//! clock the caller passes in. A wheel scroll stops the follow until the next turn begins.

pub const GLIDE_MS: f64 = 300.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    from: f64,
    to: f64,
    start: f64,
    moving: bool,
    pub following: bool,
}

impl Default for Glide {
    fn default() -> Self { Glide { from: 0.0, to: 0.0, start: 0.0, moving: false, following: true } }
}

/// Where the follow aims: the newest reply's `bottom` plus `room` at the foot of the view, but
/// never past the reply's `top` (a card taller than the view stops with its top in view). A
/// plain reply passes an infinite `top`, so it follows its newest line. Within `0..=max`.
pub fn follow_target(top: f64, bottom: f64, view_h: f64, room: f64, max: f64) -> f64 {
    (bottom + room - view_h).min(top).clamp(0.0, max.max(0.0))
}

fn ease(t: f64) -> f64 { 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3) }

impl Glide {
    /// Where the glide stands at `now`.
    pub fn at(&self, now: f64) -> f64 {
        if !self.moving { return self.to; }
        self.from + (self.to - self.from) * ease((now - self.start) / GLIDE_MS)
    }

    /// True while the position still moves.
    pub fn active(&self, now: f64) -> bool { self.moving && now - self.start < GLIDE_MS }

    /// Aims at `to`. A new target restarts the glide from where it stands.
    pub fn aim(&mut self, to: f64, now: f64) {
        if (to - self.to).abs() < 0.5 { return; }
        self.from = self.at(now);
        self.to = to;
        self.start = now;
        self.moving = true;
    }

    /// The user scrolled by hand to `pos`: stop moving and stop following.
    pub fn wheel(&mut self, pos: f64) {
        self.from = pos;
        self.to = pos;
        self.moving = false;
        self.following = false;
    }

    /// A new turn begins: follow again.
    pub fn follow(&mut self) { self.following = true; }

    pub fn reset(&mut self) { *self = Glide::default(); }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AC-012: a card that fits is shown whole; a taller one stops with its top in view.
    #[test]
    fn a_card_taller_than_the_view_stops_at_its_top() {
        let (view_h, room, max) = (300.0, 28.0, 2000.0);
        // A card from 400 to 600 fits: its foot ends the follow with the room under it.
        assert_eq!(follow_target(400.0, 600.0, view_h, room, max), 328.0);
        // A card from 400 to 1200 is taller than the view: the scroll stops at its top.
        assert_eq!(follow_target(400.0, 1200.0, view_h, room, max), 400.0);
        // A plain reply has no top to stop at, so it follows its newest line.
        assert_eq!(follow_target(f64::INFINITY, 1200.0, view_h, room, max), 928.0);
        // The bounds still hold.
        assert_eq!(follow_target(0.0, 100.0, view_h, room, max), 0.0);
        assert_eq!(follow_target(5000.0, 4000.0, view_h, room, max), 2000.0);
    }

    #[test]
    fn the_glide_eases_and_ends_within_three_hundred_ms() {
        let mut g = Glide::default();
        g.aim(200.0, 1000.0);
        let (a, b, c) = (g.at(1000.0), g.at(1100.0), g.at(1300.0));
        assert_eq!(a, 0.0);
        assert!(b > 0.0 && b < 200.0 && b > 200.0 * 100.0 / 300.0, "eased out, not linear: {b}");
        assert_eq!(c, 200.0);
        assert!(g.active(1299.0) && !g.active(1300.0));
    }

    #[test]
    fn the_wheel_ends_the_follow_until_the_next_turn() {
        let mut g = Glide::default();
        g.aim(100.0, 0.0);
        g.wheel(40.0);
        assert!(!g.following && !g.active(10.0) && g.at(10.0) == 40.0);
        g.follow();
        assert!(g.following);
    }

    #[test]
    fn with_a_screen_tick_only_the_tick_steps_the_list_and_each_picture_is_one_even_step() {
        use super::super::corner_menu::{step_time, CornerMenu, LIST_MS};
        use crate::native::model_strip::strip_lists::Open;
        let frame = 1000.0 / 60.0;
        assert_eq!(step_time(false, false, 10.0, 0.0, 0.0), Some(10.0), "no tick: every redraw steps to now");
        assert_eq!(step_time(true, false, 10.0, 0.0, frame), None, "a mouse move between two ticks steps nothing");
        assert_eq!(step_time(true, true, 10.0, 0.0, frame), Some(10.0 + frame), "the tick steps to when its picture shows");
        assert_eq!(step_time(true, false, 51.0, 0.0, frame), Some(51.0), "a tick gone quiet hands back to the timer");
        // A click at 1000 ms, then ticks 5 ms later and every screen picture after it, with a
        // mouse move 3 ms after each tick.
        let mut m = CornerMenu::default();
        m.lists.toggle(Open::Models);
        m.step(step_time(false, false, 1000.0, 0.0, 0.0).unwrap());
        let (mut seen, mut last) = (Vec::new(), 1000.0);
        for i in 0..14 {
            let now = 1005.0 + i as f64 * frame;
            m.step(step_time(true, true, now, last, frame).unwrap());
            last = now;
            seen.push((now + frame, m.top_h(), m.motion.steps));
            if let Some(t) = step_time(true, false, now + 3.0, last, frame) { m.step(t); }
            assert_eq!((m.top_h(), m.motion.steps), (seen[i].1, seen[i].2), "the mouse move changed nothing");
            if !m.moving() { break; }
        }
        let curve = |t: f64| (32.0 + 105.0 * (1.0 - (1.0 - ((t - 1000.0) / LIST_MS).clamp(0.0, 1.0)).powi(3))).round();
        assert!(seen.iter().all(|(shown, h, _)| *h == curve(*shown)), "each picture is the curve at its own time: {seen:?}");
        assert_eq!(seen.len(), 12, "a 200 ms move is 12 pictures at 60 a second");
        assert_eq!((seen[11].1, m.moving()), (137.0, false));
    }
}
