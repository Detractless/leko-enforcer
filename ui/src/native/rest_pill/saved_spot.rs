//! Where the resting pill sits. A drag saves the pill's own rectangle as four numbers in
//! `pill-position.json`; a file from the old build (two or three numbers, the old 74 by 97 slot)
//! carries over so the middle of the pill's lower edge is where the old slot's lower edge was,
//! and so does a spot saved for a pill of another size (the 75 by 30 pill before the box).
//! A missing, empty or broken file, a wrong count of numbers, or a gone screen falls back to the
//! `anchor` setting, and the pill is always pulled fully onto a present screen.

use super::pill_sizes::{pill_at, PILL_H, PILL_W};
use crate::card::{pill_slot_rect, window_frame, COMPACT_H, COMPACT_W};
use crate::move_mode::clamp_pill_slot;
use crate::native::{inside, Rect};
use std::path::Path;

/// The pill that sits at the lower middle of an old 74 by 97 slot, or of a pill of another size.
pub fn from_old_slot(slot: Rect) -> Rect { pill_at(slot.0 + slot.2 / 2.0 - PILL_W / 2.0, slot.1 + slot.3 - PILL_H) }

/// The spot the `anchor` setting names, fully on the first (main) screen.
pub fn anchor_spot(anchor: &str, screens: &[Rect]) -> Rect {
    let main = screens.first().copied().unwrap_or((0.0, 0.0, 1440.0, 900.0));
    let slot = pill_slot_rect(anchor, window_frame(anchor, main, COMPACT_W, COMPACT_H));
    clamp_pill_slot(from_old_slot(slot), &[main])
}

/// The pill's saved spot, or `None` when the file is missing, empty, broken or has a wrong count.
pub fn read(path: &Path) -> Option<Rect> { load(path).map(|(pill, _)| pill) }

/// The saved spot at today's size, and the middle of the pill as it was saved (a smaller, older
/// pill at the edge of a screen has its middle on that screen even if the bigger one's would not be).
/// A pill saved at another size keeps the middle of its lower edge, so it stays on its line.
fn load(path: &Path) -> Option<(Rect, (f64, f64))> {
    let numbers = serde_json::from_str::<Vec<f64>>(&std::fs::read_to_string(path).ok()?).ok()?;
    if !numbers.iter().all(|n| n.is_finite()) { return None; }
    let middle = |r: Rect| (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
    match numbers[..] {
        [x, y, w, h] => Some((from_old_slot((x, y, w, h)), middle((x, y, w, h)))),
        [x, y] => { let r = from_old_slot((x, y, COMPACT_W, 97.0)); Some((r, middle(r))) }
        [x, y, inset] => { let r = from_old_slot((x, y + inset, COMPACT_W, 97.0)); Some((r, middle(r))) }
        _ => None,
    }
}

/// The pill after a restart: the saved spot pulled onto its screen, or the anchor spot when
/// there is no saved spot or its screen is gone.
pub fn restore(anchor: &str, path: &Path, screens: &[Rect]) -> Rect {
    let kept = load(path).filter(|(_, mid)| screens.iter().any(|s| inside(*s, *mid))).map(|(r, _)| r);
    kept.map_or_else(|| anchor_spot(anchor, screens), |r| clamp_pill_slot(r, screens))
}

/// Writes the pill's rectangle as four numbers, whole or not at all.
pub fn save(path: &Path, pill: Rect) -> std::io::Result<()> {
    let body = serde_json::to_vec(&[pill.0, pill.1, pill.2, pill.3])?;
    let parent = path.parent().ok_or_else(|| std::io::Error::other("missing parent"))?;
    std::fs::create_dir_all(parent)?;
    let temporary = path.with_extension("tmp");
    std::fs::write(&temporary, body)?;
    std::fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::move_mode::{drag_slot, PressDrag, Release};
    use crate::native::controller::Controller;

    const ANCHORS: [&str; 6] = ["bottom-center", "bottom-left", "bottom-right", "top-left", "top-center", "top-right"];

    fn file(name: &str, body: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("leko-pill-spot-{}-{name}.json", std::process::id()));
        std::fs::write(&path, body).unwrap();
        path
    }

    fn fully_on(r: Rect, s: Rect) -> bool { r.0 >= s.0 + 6.0 && r.0 + r.2 <= s.0 + s.2 - 6.0 && r.1 >= s.1 + 45.0 && r.1 + r.3 <= s.1 + s.3 - 6.0 }

    #[test]
    fn a_drag_moves_the_pill_keeps_it_on_screen_and_opens_nothing() {
        let screens = [(0.0, 0.0, 1000.0, 900.0), (1000.0, 0.0, 800.0, 700.0)];
        let from = pill_at(500.0, 400.0);
        let at = |mouse: (f64, f64), grab: (f64, f64)| drag_slot(from, grab, mouse, &screens);
        assert_eq!(at((995.0, 895.0), (520.0, 410.0)), (939.0, 839.0, 55.0, 55.0), "6 pt from the right and bottom edges");
        assert_eq!(at((5.0, 5.0), (520.0, 410.0)), (6.0, 45.0, 55.0, 55.0), "6 pt from the left, 45 pt under the top");
        assert_eq!(at((1790.0, 690.0), (520.0, 410.0)), (1739.0, 639.0, 55.0, 55.0), "the second screen has its own edges");
        assert_eq!(at((1010.0, 300.0), (550.0, 410.0)).0, 1006.0, "the pill stays on the screen the pointer is on");
        for s in screens {
            for (fx, fy) in [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0), (0.02, 0.98), (0.98, 0.02)] {
                let mouse = (s.0 + fx * (s.2 - 1.0), s.1 + fy * (s.3 - 1.0));
                assert!(fully_on(at(mouse, (520.0, 410.0)), s), "{mouse:?} on {s:?}");
            }
        }
        let (mut press, mut c) = (PressDrag::default(), Controller::new(false));
        press.press((520.0, 410.0), from);
        assert!(press.moved((523.9, 410.0), &screens).is_none(), "under 4 pt is still a click");
        assert!(press.moved((524.0, 410.0), &screens).is_some(), "4 pt or more is a drag");
        assert_eq!(press.release(), Release::Dragged);
        assert!(!c.card.active && c.take_posts().is_empty() && c.state == "idle", "a drag opens nothing and sends nothing");
        println!("a drag moves the pill keeps it on screen and opens nothing: ok");
    }

    #[test]
    fn a_spot_saved_by_the_robot_build_puts_the_pill_at_the_robots_lower_middle() {
        let screens = [(0.0, 0.0, 1600.0, 1200.0)];
        // The old slot (200, 300, 74, 97): its lower edge is at y 397 with its middle at x 237.
        for (name, body) in [("two", "[200,300]"), ("three", "[200,264,36]")] {
            let pill = restore("bottom-center", &file(name, body), &screens);
            assert_eq!(pill, (209.5, 342.0, 55.0, 55.0), "{name} numbers");
            assert_eq!((pill.0 + pill.2 / 2.0, pill.1 + pill.3), (237.0, 397.0), "the lower edge's middle stays put");
        }
        println!("a spot saved by the robot build puts the pill at the robots lower middle: ok");
    }

    #[test]
    fn a_saved_pill_spot_reads_back_to_the_same_point() {
        let screens = [(0.0, 0.0, 1600.0, 1200.0)];
        let path = std::env::temp_dir().join(format!("leko-pill-spot-{}-save.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        save(&path, pill_at(321.5, 654.0)).unwrap();
        let numbers: Vec<f64> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(numbers, vec![321.5, 654.0, 55.0, 55.0], "the pill's rectangle as four numbers");
        assert_eq!(read(&path), Some((321.5, 654.0, 55.0, 55.0)));
        assert_eq!(restore("bottom-center", &path, &screens), (321.5, 654.0, 55.0, 55.0), "the same point");
        // Only a drag writes: a click, a second click and a held press leave a missing file missing.
        let other = std::env::temp_dir().join(format!("leko-pill-spot-{}-never.json", std::process::id()));
        let _ = std::fs::remove_file(&other);
        let (mut press, mut c) = (PressDrag::default(), Controller::new(false));
        for now in [1000.0, 2000.0] {
            press.press((10.0, 10.0), pill_at(0.0, 0.0));
            assert_eq!(press.release(), Release::Click);
            c.click_down(now);
        }
        assert!(!other.exists(), "opening and shutting the bar never writes the spot");
        let app = include_str!("../app.rs");
        assert_eq!(app.matches("self.save()").count(), 1, "one place saves");
        assert!(app.contains("Release::Dragged => self.save(),"), "and it is the end of a drag");
        println!("a saved pill spot reads back to the same point: ok");
    }

    #[test]
    fn a_missing_or_broken_spot_falls_back_to_the_anchor_setting_and_stays_on_screen() {
        let screens = [(0.0, 0.0, 1440.0, 900.0)];
        assert_eq!(anchor_spot("bottom-center", &screens), (692.5, 805.0, 55.0, 55.0), "bottom middle, where the old slot's lower middle was");
        let missing = std::env::temp_dir().join("leko-pill-spot-no-such-file.json");
        let bad = [("empty", ""), ("broken", "{not json"), ("one", "[100]"), ("five", "[1,2,3,4,5]"), ("text", "[\"a\",\"b\"]"), ("gone", "[5000,400,60,24]")];
        for anchor in ANCHORS {
            let want = anchor_spot(anchor, &screens);
            assert!(fully_on(want, screens[0]), "{anchor}: {want:?} is fully on the screen");
            assert_eq!(restore(anchor, &missing, &screens), want, "{anchor}: a missing file");
            for (name, body) in bad { assert_eq!(restore(anchor, &file(name, body), &screens), want, "{anchor}: {name}"); }
        }
        let far = file("far", "[5000,400,60,24]");
        assert_eq!(restore("bottom-center", &far, &[(0.0, 0.0, 1440.0, 900.0), (4000.0, 0.0, 2000.0, 900.0)]), (5002.5, 369.0, 55.0, 55.0), "its screen is back");
        assert_eq!(restore("bottom-center", &file("edge", "[1400,880,60,24]"), &screens), (1379.0, 839.0, 55.0, 55.0), "a spot half off its screen is pulled back on");
        println!("a missing or broken spot falls back to the anchor setting and stays on screen: ok");
    }

    /// AC-007: a spot saved for an older, bigger or smaller pill keeps the whole 55 by 55 pill on the screen.
    #[test]
    fn a_spot_saved_at_the_edge_keeps_the_bigger_pill_on_the_screen() {
        let screens = [(0.0, 0.0, 1440.0, 900.0), (1440.0, 0.0, 1000.0, 800.0)];
        // Each spot is the old pill pressed into an edge or corner of a screen.
        for (name, body) in [("right", "[1374,400,60,24]"), ("bottom", "[700,870,60,24]"), ("corner", "[1374,870,60,24]"), ("second", "[2374,770,60,24]"), ("top", "[10,45,60,24]"), ("big corner", "[1344,858,90,36]"), ("big middle", "[600,400,90,36]")] {
            let pill = restore("bottom-center", &file(name, body), &screens);
            assert_eq!((pill.2, pill.3), (55.0, 55.0), "{name}: the pill's size now");
            let on = screens.iter().any(|s| pill.0 >= s.0 && pill.1 >= s.1 && pill.0 + pill.2 <= s.0 + s.2 && pill.1 + pill.3 <= s.1 + s.3);
            assert!(on, "{name}: {pill:?} is wholly on one screen");
        }
        let corner = restore("bottom-center", &file("corner2", "[1374,870,60,24]"), &screens);
        assert_eq!((corner.0 + corner.2 / 2.0, corner.1 + corner.3), (1404.0, 894.0), "over its old middle and 6 pt from the foot");
        let pressed = restore("bottom-center", &file("corner3", "[1400,870,60,24]"), &screens);
        assert_eq!((pressed.0 + pressed.2, pressed.1 + pressed.3), (1434.0, 894.0), "kept 6 pt from the corner");
        let big = |body: &str| restore("bottom-center", &file("big", body), &screens);
        assert_eq!(big("[1344,858,90,36]"), (1361.5, 839.0, 55.0, 55.0), "a 90 by 36 spot keeps the middle of its lower edge");
        assert_eq!(big("[600,400,90,36]"), (617.5, 381.0, 55.0, 55.0), "in the middle of the screen its lower middle does not move");
        // The 75 by 30 pill from before the box: the box stands on the same line over the same middle.
        let before = restore("bottom-center", &file("before-box", "[682.5,830,75,30]"), &screens);
        assert_eq!(before, (692.5, 805.0, 55.0, 55.0), "the box takes the old pill's lower middle");
        assert_eq!(restore("bottom-center", &file("same", "[300,400,55,55]"), &screens), (300.0, 400.0, 55.0, 55.0), "a box saved as a box does not move");
    }
}
