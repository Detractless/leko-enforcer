//! The state behind the message bar's top strip: which part the pointer is over, the mute
//! choice and the open list. The column has no floating capsule; it keeps a 6 pt top margin.

use crate::native::model_strip::strip_lists::StripLists;
use crate::native::settings_pages::page_rows::TimeChoice;
use crate::native::model_strip::strip_sizes::STRIP_H;

/// The column's width; a test below pins it to the one the layers use.
#[cfg(test)]
const CARD_W: f64 = crate::corner_column::COLUMN_W;

/// The space above the thread, where the capsule used to float.
pub const TOP_MARGIN: f64 = 6.0;

/// How long a list takes to open or fold.
pub const LIST_MS: f64 = 200.0;
/// The frame period while a list opens or folds.
pub const LIST_FRAME_MS: f64 = 16.0;

/// A screen tick silent for this long is taken as stopped (the screen is locked or asleep), and
/// the timer moves the list again.
pub const TICK_QUIET_MS: f64 = 50.0;

/// The time this redraw steps the list to, if it may step it. While the screen's tick runs,
/// only the tick steps the list, to the moment its picture is shown (`lead` ms ahead), so each
/// picture on screen is one even step; a mouse move or timer in between steps nothing. With
/// no tick, or one gone quiet, every redraw steps it to now.
pub fn step_time(tick_on: bool, in_tick: bool, now: f64, last_tick: f64, lead: f64) -> Option<f64> {
    if in_tick { return Some(now + lead); }
    (!tick_on || now - last_tick > TICK_QUIET_MS).then_some(now)
}

/// What the app keeps about the screen's tick: whether it runs, when it last came and how far
/// ahead its picture is shown.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ticks {
    pub on: bool,
    last: f64,
    lead: f64,
    in_tick: bool,
    /// Test pill only: one row per redraw of a move, as
    /// [time stepped to, 1 if from the tick, top height, window height, steps so far].
    pub log: Option<Vec<[f64; 5]>>,
}

impl Ticks {
    /// The time this redraw steps the list to, if it may step it.
    pub fn step_time(&self, now: f64) -> Option<f64> { step_time(self.on, self.in_tick, now, self.last, self.lead) }

    /// A tick came: the redraw that follows steps the list to the picture `lead` ms ahead.
    pub fn begin(&mut self, now: f64, lead: f64) { (self.last, self.lead, self.in_tick) = (now, lead, true); }

    pub fn end(&mut self) { self.in_tick = false; }

    /// Notes a finished redraw: the time it stepped to, if it stepped, and whether the tick runs now.
    pub fn note(&mut self, menu: &CornerMenu, on: bool, at: Option<f64>, win_h: f64, now: f64) {
        let row = [at.unwrap_or(now), f64::from(u8::from(self.in_tick)), menu.top_h(), win_h, f64::from(menu.motion.steps)];
        if menu.moving() || self.on { if let Some(log) = self.log.as_mut().filter(|l| l.len() < 400) { log.push(row); } }
        if on && !self.on { self.last = now; }
        self.on = on;
    }
}

/// The drawn height of the list while it eases toward the real one. The app steps it once per
/// screen picture; where nothing steps it, the list is drawn at its real height at once.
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

/// The list row the pointer is over. The model button is never lit, so it has no entry.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Hot { #[default] None, Row(usize) }

/// A press on the bar rests this long before the shade shows, so a plain click, even a slow
/// one, draws nothing.
pub const HOLD_WAIT_MS: f64 = 250.0;
/// The shade then takes this long to sweep across the bar; at the end the menu opens.
pub const HOLD_MS: f64 = 550.0;
/// A shade let go early runs back to nothing in at most this long.
pub const HOLD_BACK_MS: f64 = 180.0;
/// A pointer that moves farther than this from where it went down ends the hold.
pub const HOLD_SLOP: f64 = 4.0;

/// The press held on the bar: when and where it went down, or when and how far across it was let go.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BarHold { down: Option<(f64, (f64, f64))>, back: Option<(f64, f64)> }

impl BarHold {
    pub fn press(&mut self, now: f64, at: (f64, f64)) { *self = BarHold { down: Some((now, at)), back: None }; }

    /// How far across the bar the shade is drawn, from 0 to 1.
    pub fn shade(&self, now: f64) -> f64 {
        if let Some((start, _)) = self.down { return ((now - start - HOLD_WAIT_MS) / HOLD_MS).clamp(0.0, 1.0); }
        self.back.map_or(0.0, |(t, from)| from * (1.0 - (now - t) / HOLD_BACK_MS).clamp(0.0, 1.0))
    }

    /// The stretch the shade is on now, as (where it ends: 1 or 0, ms it still rests, ms it then
    /// runs, when it began). The screen is handed the whole stretch at the press or the let-go,
    /// so no timer of the app has to draw its steps.
    pub fn leg(&self, now: f64) -> Option<(f64, f64, f64, f64)> {
        let Some((start, _)) = self.down else { return self.back.filter(|_| self.shade(now) > 0.0).map(|(t, _)| (0.0, 0.0, t + HOLD_BACK_MS - now, t)) };
        let rest = (start + HOLD_WAIT_MS - now).max(0.0);
        Some((1.0, rest, (start + HOLD_WAIT_MS + HOLD_MS - now - rest).max(0.0), start))
    }

    /// The button came up: the shade runs back from where it is.
    pub fn release(&mut self, now: f64) { if self.down.is_some() { *self = BarHold { down: None, back: Some((now, self.shade(now))) }; } }

    /// One check with the pointer at `at` and the button `down` or up. True, once, when the
    /// shade has gone all the way across; a button that came up or a pointer that moved ends it.
    pub fn step(&mut self, now: f64, at: (f64, f64), down: bool) -> bool {
        let Some((_, from)) = self.down else { if self.shade(now) <= 0.0 { self.back = None; } return false };
        if !down || (at.0 - from.0).hypot(at.1 - from.1) > HOLD_SLOP { self.release(now); return false; }
        if self.shade(now) < 1.0 { return false; }
        *self = BarHold::default();
        true
    }

    /// True while the button is held or the shade still runs back, so redraws keep coming.
    pub fn active(&self, now: f64) -> bool { self.down.is_some() || self.shade(now) > 0.0 }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CornerMenu {
    pub lists: StripLists,
    pub muted: bool,
    pub time_style: TimeChoice,
    pub hot: Hot,
    /// The pointer is somewhere inside the column, as the last redraw saw it.
    pub pointer_in: bool,
    pub motion: ListMotion,
    /// The press held on the bar that opens the menu.
    pub hold: BarHold,
}

impl CornerMenu {
    /// The Settings page's tappable rows as (label, dimmed), from the page's one row list.
    pub fn rows(&self) -> Vec<(&'static str, bool)> {
        let lists = &self.lists;
        (0..lists.page_items()).filter_map(|i| lists.page_action(i)).map(|a| (a.label(), a.is_dim())).collect()
    }

    pub fn is_open(&self) -> bool { self.lists.is_open() }

    /// How many rows the open list has, if one is open.
    pub fn rows_open(&self) -> Option<usize> { self.lists.open_rows() }

    /// The height the open list adds once it stands still.
    fn list_h(&self) -> f64 { if self.lists.settings() { self.lists.page_extra() } else { self.lists.list_extra() } }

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

    /// How much taller than drawn now the list is at the tallest point of the move under way.
    /// The window keeps this room for the whole move, so it is resized once and not per step.
    pub fn room_above(&self) -> f64 { if self.motion.moving { self.motion.from.max(self.motion.to) - self.motion.at } else { 0.0 } }

    pub fn close(&mut self) { self.lists.fold(); self.hot = Hot::None; }

    /// A conversation ended: the list folds at once, but the mute and model choices stay.
    pub fn reset(&mut self) { self.close(); (self.motion, self.hold) = Default::default(); }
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
        assert_eq!(CARD_W, 372.0);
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
        assert_eq!((m.top_h(), m.moving()), (32.0, false));
        m.lists.toggle(Open::Models);
        assert_eq!(m.top_h(), 137.0, "where nothing steps it, the list is at full height at once");
        let up = run(&mut m, 1000.0);
        assert_eq!((up[0], up[12]), (32.0, 137.0), "it starts folded and lands exactly on the full height");
        assert!(up.windows(2).all(|w| w[1] >= w[0]) && up.iter().all(|h| *h <= 137.0), "never backwards, never past: {up:?}");
        assert!(up[6] > 32.0 + 105.0 * 0.8, "fast at first: {} at 96 ms", up[6]);
        assert!(!m.moving(), "nothing is left running");
        assert_eq!(m.motion.steps, 13);
        m.step(5000.0);
        assert_eq!((m.top_h(), m.moving()), (137.0, false), "a later redraw changes nothing");
        m.close();
        let down = run(&mut m, 6000.0);
        assert_eq!((down[0], down[12]), (137.0, 32.0));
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
        assert_eq!((swap[0], swap[12]), (137.0, 139.0), "the Settings page: 183 pt of bar less its 44 pt of typing line");
        assert!(swap.iter().all(|h| *h >= 137.0), "it never folds to nothing on the way: {swap:?}");
        // Folding, then the menu is opened again 48 ms in: it turns around from where it is.
        m.close();
        m.step(2000.0);
        m.step(2048.0);
        let mid = m.top_h();
        assert!(mid > 32.0 && mid < 139.0, "partly folded: {mid}");
        m.lists.toggle(Open::Menu);
        let back = run(&mut m, 2064.0);
        assert_eq!((back[0], back[12]), (mid, 139.0), "no jump at the turn");
        assert!(!m.moving());
        // The conversation ends with a list open: it is gone at once, with nothing left to step.
        m.lists.toggle(Open::Models);
        m.step(3000.0);
        m.reset();
        assert_eq!((m.top_h(), m.moving()), (32.0, false));
        m.step(3016.0);
        assert!(!m.moving());
    }

    #[test]
    fn with_a_screen_tick_only_the_tick_steps_the_list_and_each_picture_is_one_even_step() {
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

    #[test]
    fn the_window_keeps_the_tallest_room_of_a_move_so_it_is_resized_once() {
        let mut m = CornerMenu::default();
        assert_eq!(m.room_above(), 0.0);
        m.lists.toggle(Open::Models);
        m.step(0.0);
        assert_eq!(m.top_h() + m.room_above(), 137.0, "the room is there from the first step");
        for at in [16.0, 64.0, 150.0] { m.step(at); assert_eq!(m.top_h() + m.room_above(), 137.0, "and stays: {at}"); }
        m.step(LIST_MS);
        assert_eq!((m.top_h(), m.room_above()), (137.0, 0.0));
        m.close();
        for at in [1000.0, 1016.0, 1100.0, 1190.0] { m.step(at); assert_eq!(m.top_h() + m.room_above(), 137.0, "folding keeps it: {at}"); }
        m.step(1000.0 + LIST_MS);
        assert_eq!((m.top_h(), m.room_above()), (32.0, 0.0), "the window shrinks once, with the last step");
    }

    #[test]
    fn the_two_rows_read_mute_voice_and_exit() {
        let mut m = CornerMenu::default();
        assert_eq!(m.rows().iter().map(|r| r.0).collect::<Vec<_>>(), ["Mute voice", "Time style", "Models", "Exit"]);
        m.muted = true;
        assert_eq!(m.rows().iter().map(|r| r.0).collect::<Vec<_>>(), ["Mute voice", "Time style", "Models", "Exit"], "the names stay; the switch shows the on or off state");
    }

    #[test]
    fn a_hold_waits_a_quarter_of_a_second_then_shades_the_bar_across_and_opens_at_eight_tenths() {
        assert_eq!((HOLD_WAIT_MS, HOLD_MS, HOLD_WAIT_MS + HOLD_MS, HOLD_SLOP), (250.0, 550.0, 800.0, 4.0));
        let (mut h, at) = (BarHold::default(), (50.0, 60.0));
        assert!(!h.active(0.0) && !h.step(0.0, at, true), "nothing is held at rest");
        h.press(1000.0, at);
        assert_eq!((h.shade(1000.0), h.shade(1150.0), h.shade(1250.0)), (0.0, 0.0, 0.0), "a plain click, even one a quarter second long, draws nothing");
        assert_eq!((h.shade(1525.0), h.shade(1800.0)), (0.5, 1.0));
        assert_eq!((h.leg(1040.0), h.leg(1525.0)), (Some((1.0, 210.0, 550.0, 1000.0)), Some((1.0, 0.0, 275.0, 1000.0))), "one stretch, handed over at the press");
        assert!(!h.step(1799.0, at, true) && h.active(1799.0), "not yet across");
        assert!(h.step(1800.0, (53.0, 60.0), true), "across: the menu opens, and a 3 pt shake is still a hold");
        assert!(!h.step(1816.0, at, true) && !h.active(1816.0) && h.shade(1816.0) == 0.0, "it opens once and the shade is gone");
        // Let go at the halfway point: the shade runs back from there and nothing opens.
        h.press(2000.0, at);
        assert!(!h.step(2525.0, at, false));
        assert_eq!((h.shade(2525.0), h.shade(2615.0), h.shade(2705.0)), (0.5, 0.25, 0.0));
        assert_eq!((h.leg(2615.0), h.leg(2705.0)), (Some((0.0, 0.0, 90.0, 2525.0)), None), "one stretch back");
        assert!(h.active(2615.0) && !h.active(2705.0), "redraws stop when the shade is back");
        assert!(!h.step(3000.0, at, true), "holding again without a new press opens nothing");
        // A pointer that moves 5 pt, as when text is picked, ends the hold; so does closing the column.
        h.press(4000.0, at);
        assert!(!h.step(4300.0, (55.0, 60.0), true) && !h.step(5000.0, (55.0, 60.0), true));
        let mut m = CornerMenu::default();
        m.hold.press(0.0, at);
        m.reset();
        assert!(!m.hold.active(10.0) && !m.hold.step(900.0, at, true));
    }
}
