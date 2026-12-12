use std::path::Path;

type Rect = (f64, f64, f64, f64);

pub fn clamp(rect: Rect, screen: Rect) -> Rect {
    let (x, y, w, h) = rect;
    let (sx, sy, sw, sh) = screen;
    (x.clamp(sx, (sx + sw - w).max(sx)), y.clamp(sy, (sy + sh - h).max(sy)), w, h)
}

pub fn clamp_displays(rect: Rect, screens: &[Rect]) -> Rect {
    screens.iter().map(|screen| clamp(rect, *screen)).min_by(|a, b| {
        let dist = |r: &Rect| (r.0 - rect.0).powi(2) + (r.1 - rect.1).powi(2);
        dist(a).total_cmp(&dist(b))
    }).unwrap_or(rect)
}

const EDGE_GAP: f64 = 6.0;
const TOP_GAP: f64 = 45.0;

/// Keeps the whole robot slot on a screen, with a small gap at the edges and below the menu bar.
pub fn clamp_pill_slot(slot: Rect, screens: &[Rect]) -> Rect {
    screens.iter().map(|s| {
        let area = (s.0 + EDGE_GAP, s.1 + TOP_GAP,
            (s.2 - 2.0 * EDGE_GAP).max(0.0), (s.3 - TOP_GAP - EDGE_GAP).max(0.0));
        clamp(slot, area)
    }).min_by(|a, b| {
        let dist = |r: &Rect| (r.0 - slot.0).powi(2) + (r.1 - slot.1).powi(2);
        dist(a).total_cmp(&dist(b))
    }).unwrap_or(slot)
}

pub fn clamp_pill_window(rect: Rect, anchor: &str, screens: &[Rect]) -> Rect {
    let slot = crate::card::pill_slot_rect(anchor, rect);
    let bounded = clamp_pill_slot(slot, screens);
    (rect.0 + bounded.0 - slot.0, rect.1 + bounded.1 - slot.1, rect.2, rect.3)
}

/// The pill slot after a restart: the saved spot pulled onto a visible screen, or the anchor spot.
pub fn restore_slot(anchor: &str, path: &Path, screens: &[Rect]) -> Rect {
    use crate::card::{window_frame, CAPSULE_INSET, COMPACT_H, COMPACT_W, SLOT_H};
    let primary = screens.first().copied().unwrap_or((0.0, 0.0, 1440.0, 900.0));
    let rect = restore_displays(path, window_frame(anchor, primary, COMPACT_W, COMPACT_H), screens);
    (rect.0, rect.1 + CAPSULE_INSET, COMPACT_W, SLOT_H)
}

/// The compact window around a pill slot, which is what gets saved.
pub fn slot_window(slot: Rect) -> Rect {
    use crate::card::{CAPSULE_INSET, COMPACT_H, COMPACT_W};
    (slot.0, slot.1 - CAPSULE_INSET, COMPACT_W, COMPACT_H)
}

/// The slot while dragging: where it started plus how far the mouse moved, kept on screen.
pub fn drag_slot(from: Rect, start: (f64, f64), mouse: (f64, f64), screens: &[Rect]) -> Rect {
    clamp_pill_slot((from.0 + mouse.0 - start.0, from.1 + mouse.1 - start.1, from.2, from.3), screens)
}

/// How far the mouse must travel from the press before a click becomes a drag.
pub const DRAG_START: f64 = 4.0;

/// What a mouse release means after a press on the robot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Release { Idle, Click, Dragged }

/// One press on the robot, from press to release. A short wiggle stays a click; a longer move
/// is a drag that moves the robot and never toggles the card.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PressDrag { start: Option<((f64, f64), Rect)>, dragging: bool }

impl PressDrag {
    pub fn press(&mut self, mouse: (f64, f64), slot: Rect) { self.start = Some((mouse, slot)); self.dragging = false; }

    pub fn pressed(&self) -> bool { self.start.is_some() }

    pub fn dragging(&self) -> bool { self.dragging }

    /// The mouse moved with the button down. Returns the new slot once the press is a drag.
    pub fn moved(&mut self, mouse: (f64, f64), screens: &[Rect]) -> Option<Rect> {
        let (from_mouse, from) = self.start?;
        if !self.dragging && (mouse.0 - from_mouse.0).hypot(mouse.1 - from_mouse.1) <= DRAG_START { return None; }
        self.dragging = true;
        Some(drag_slot(from, from_mouse, mouse, screens))
    }

    /// The button came up, here or anywhere on screen. The state is clear afterwards.
    pub fn release(&mut self) -> Release {
        let out = match (self.start.is_some(), self.dragging) { (false, _) => Release::Idle, (true, false) => Release::Click, (true, true) => Release::Dragged };
        *self = PressDrag::default();
        out
    }
}

pub fn restore_displays(path: &Path, fallback: Rect, screens: &[Rect]) -> Rect {
    let position = std::fs::read_to_string(path).ok()
        .and_then(|s| serde_json::from_str::<Vec<f64>>(&s).ok())
        .filter(|v| (v.len() == 2 || v.len() == 3) && v.iter().all(|n| n.is_finite()))
        .map(|v| (v[0], v[1] + v.get(2).copied().unwrap_or(0.0) - crate::card::CAPSULE_INSET));
    let rect = position.map_or(fallback, |(x, y)| (x, y, fallback.2, fallback.3));
    let slot = (rect.0, rect.1 + crate::card::CAPSULE_INSET, rect.2, crate::card::SLOT_H);
    let visible = clamp_pill_slot(slot, screens);
    (rect.0 + visible.0 - slot.0, rect.1 + visible.1 - slot.1, rect.2, rect.3)
}

/// The panel around a closed pill: the saved compact window.
pub fn panel_window(slot: Rect) -> Rect { slot_window(slot) }

/// Clear space (above, below) the slot inside `visible`, a top-left screen visibleFrame.
pub fn card_space(slot: Rect, visible: Rect) -> (f64, f64) {
    (slot.1 - visible.1, visible.1 + visible.3 - (slot.1 + slot.3))
}

/// Where an open card goes, in global top-left coordinates. It opens above the pill and
/// flips below only when it does not fit above and there is more room below. The card is
/// kept inside `visible` and the slot never moves. Returns (panel, card, side).
pub fn card_placement(slot: Rect, card: (f64, f64), visible: Rect, gap: f64) -> (Rect, Rect, &'static str) {
    let (above, below) = card_space(slot, visible);
    let flip = above < card.1 + gap && below > above;
    let y = if flip { slot.1 + slot.3 + gap } else { slot.1 - gap - card.1 };
    let y = y.clamp(visible.1, (visible.1 + visible.3 - card.1).max(visible.1));
    let x = (slot.0 + slot.2 / 2.0 - card.0 / 2.0).clamp(visible.0, (visible.0 + visible.2 - card.0).max(visible.0));
    let rect = (x, y, card.0, card.1);
    let pad = panel_window(slot);
    let (l, t) = (pad.0.min(x - 16.0), pad.1.min(y - 8.0));
    let (r, b) = ((pad.0 + pad.2).max(x + card.0 + 16.0), (pad.1 + pad.3).max(y + card.1 + 8.0));
    ((l, t, r - l, b - t), rect, if flip { "below" } else { "above" })
}

pub fn save(path: &Path, rect: Rect) -> std::io::Result<()> {
    let body = serde_json::to_vec(&(rect.0, rect.1, crate::card::CAPSULE_INSET))?;
    let parent = path.parent().ok_or_else(|| std::io::Error::other("missing parent"))?;
    std::fs::create_dir_all(parent)?;
    let temporary = path.with_extension("tmp");
    std::fs::write(&temporary, body)?;
    std::fs::rename(temporary, path)
}

pub fn clear_saved_position(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn movement_clamps_and_anchors_card() {
        use crate::card::{CAPSULE_INSET, COMPACT_H, COMPACT_W, SLOT_H};
        let compact = clamp((-100.0, 850.0, COMPACT_W, COMPACT_H), (0.0, 0.0, 1000.0, 900.0));
        assert_eq!(compact, (0.0, 900.0 - COMPACT_H, COMPACT_W, COMPACT_H));
        let slot = (compact.0, compact.1 + CAPSULE_INSET, COMPACT_W, SLOT_H);
        let (panel, card, side) = card_placement(slot, (348.0, 260.0), (0.0, 25.0, 1000.0, 875.0), 8.0);
        assert_eq!((side, card.0, card.1 + card.3), ("above", 0.0, slot.1 - 8.0), "near the bottom it opens above");
        assert!(panel.0 <= card.0 - 16.0 && panel.1 + panel.3 >= slot.1 + slot.3 + CAPSULE_INSET, "the panel holds card and pill");
    }
    #[test]
    fn visible_pill_has_equal_side_and_bottom_gaps_without_moving_top() {
        let screen = [(0.0, 0.0, 1710.0, 1107.0)];
        use crate::card::{CAPSULE_INSET, COMPACT_H, COMPACT_W, SLOT_H};
        let rect = (0.0, 0.0, COMPACT_W, COMPACT_H);
        let left = clamp_pill_window((-100.0, 300.0, rect.2, rect.3), "bottom-center", &screen);
        let right = clamp_pill_window((1800.0, 300.0, rect.2, rect.3), "bottom-center", &screen);
        let top = clamp_pill_window((500.0, -100.0, rect.2, rect.3), "bottom-center", &screen);
        let bottom = clamp_pill_window((500.0, 1200.0, rect.2, rect.3), "bottom-center", &screen);
        assert_eq!(left.0, 6.0);
        assert_eq!(1710.0 - (right.0 + COMPACT_W), 6.0);
        assert_eq!(top.1 + CAPSULE_INSET, 45.0);
        assert_eq!(1107.0 - (bottom.1 + CAPSULE_INSET + SLOT_H), 6.0);
    }

    #[test]
    fn edge_clamp_tracks_pill_in_expanded_card_and_restores_position() {
        let screen = [(0.0, 0.0, 1710.0, 1107.0)];
        for anchor in ["top-left", "bottom-right", "bottom-center"] {
            let moved = clamp_pill_window((1800.0, 1200.0, 380.0, 292.0), anchor, &screen);
            let slot = crate::card::pill_slot_rect(anchor, moved);
            assert_eq!(1710.0 - (slot.0 + slot.2), 6.0);
            assert_eq!(1107.0 - (slot.1 + slot.3), 6.0);
            assert_eq!(clamp_pill_slot(slot, &screen), slot);
        }
    }

    #[test]
    fn card_opens_above_by_default_and_below_only_near_the_top() {
        let visible = (0.0, 25.0, 1000.0, 875.0);
        for y in [700.0, 450.0, 340.0] {
            let slot = (420.0, y, 74.0, 97.0);
            let (_, card, side) = card_placement(slot, (348.0, 292.0), visible, 8.0);
            assert_eq!((side, card.1 + card.3), ("above", y - 8.0));
            assert_eq!(card.0 + card.2 / 2.0, slot.0 + slot.2 / 2.0);
        }
        let (_, card, side) = card_placement((420.0, 60.0, 74.0, 97.0), (348.0, 292.0), visible, 8.0);
        assert_eq!((side, card.1), ("below", 165.0));
    }
    #[test]
    fn legacy_position_preserves_pill_location() {
        let path = std::env::temp_dir().join(format!("leko-legacy-position-{}.json", std::process::id()));
        std::fs::write(&path, "[200,300]").unwrap();
        let rect = restore_displays(&path, (0.0, 0.0, crate::card::COMPACT_W, crate::card::COMPACT_H), &[(0.0, 0.0, 1000.0, 900.0)]);
        assert_eq!(rect.1 + crate::card::CAPSULE_INSET, 300.0);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn interrupted_drag_recovers_input() {
        use crate::native_input::{CursorPoint, NativeInput, TestCursor};
        let mut input = NativeInput::new((0.0, 0.0, 160.0, 56.0), TestCursor { point: Some(CursorPoint { x: 20.0, y: 20.0 }) });
        input.poll();
        assert!(!input.update_drag(true));
        input.provider.point = Some(CursorPoint { x: 500.0, y: 500.0 });
        input.poll();
        assert!(input.update_drag(false));
        assert!(input.ignores_mouse);
    }
    #[test]
    fn a_small_wiggle_is_a_click_and_a_longer_move_is_a_drag() {
        let screens = [(0.0, 0.0, 1000.0, 900.0)];
        let slot = (400.0, 400.0, 74.0, 97.0);
        let mut press = PressDrag::default();
        assert_eq!(press.release(), Release::Idle, "a release with no press does nothing");
        press.press((420.0, 430.0), slot);
        assert!(press.pressed() && press.moved((423.0, 432.0), &screens).is_none(), "3.6 pt is still a click");
        assert_eq!(press.release(), Release::Click);
        assert!(!press.pressed(), "the state clears on release");
        press.press((420.0, 430.0), slot);
        assert_eq!(press.moved((425.0, 430.0), &screens), Some((405.0, 400.0, 74.0, 97.0)), "5 pt is a drag");
        assert!(press.dragging());
        assert_eq!(press.moved((421.0, 430.0), &screens), Some((401.0, 400.0, 74.0, 97.0)), "it stays a drag when the mouse comes back");
        assert_eq!(press.release(), Release::Dragged);
        assert_eq!((press.pressed(), press.dragging(), press.release()), (false, false, Release::Idle));
    }

    #[test]
    fn secondary_displays_and_removal_keep_pill_visible() {
        let screens = [(0.0, 0.0, 1000.0, 900.0), (-800.0, 0.0, 800.0, 900.0)];
        let secondary = (-700.0, 200.0, 160.0, 56.0);
        assert_eq!(clamp_displays(secondary, &screens), secondary);
        assert_eq!(clamp_displays(secondary, &screens[..1]).0, 0.0);
    }
    #[test]
    fn card_stays_inside_the_visible_frame() {
        let visible = (0.0, 25.0, 1000.0, 875.0);
        let (_, card, side) = card_placement((-20.0, 200.0, 74.0, 97.0), (348.0, 400.0), visible, 8.0);
        assert_eq!((side, card.0), ("below", 0.0));
        assert!(card.1 >= 25.0 && card.1 + card.3 <= 900.0);
        let (_, card, _) = card_placement((900.0, 860.0, 74.0, 97.0), (348.0, 900.0), visible, 8.0);
        assert_eq!((card.0 + card.2, card.1), (1000.0, 25.0));
    }
    #[test]
    fn saved_position_restores_on_available_display() {
        let path = std::env::temp_dir().join(format!("leko-move-test-{}.json", std::process::id()));
        save(&path, (3000.0, 500.0, 160.0, 56.0)).unwrap();
        assert_eq!(restore_displays(&path, (0.0, 0.0, 74.0, 56.0), &[(0.0, 0.0, 1000.0, 900.0)]), (920.0, 500.0, 74.0, 56.0));
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn clear_saved_position_removes_file_once() {
        let dir = std::env::temp_dir().join(format!("leko-clear-position-{}.json", std::process::id()));
        std::fs::write(&dir, "[200,300,44]").unwrap();
        clear_saved_position(&dir).unwrap();
        assert_eq!(std::fs::metadata(&dir).is_ok(), false);
        clear_saved_position(&dir).unwrap();
    }
}

/// The global push to talk hotkey through Carbon (Control+Option+Space, press and release).
/// Carbon calls the handler on the main thread from the app run loop, so nothing polls.
#[cfg(target_os = "macos")]
mod shortcut {
    use std::ffi::c_void;
    use std::sync::OnceLock;
    pub const PUSH_TO_TALK: u32 = 2;
    static CALLBACK: OnceLock<fn(u32, bool)> = OnceLock::new();
    const SIGNATURE: u32 = u32::from_be_bytes(*b"Leko");
    const PRESSED: u32 = 5;
    const RELEASED: u32 = 6;
    #[repr(C)]
    struct EventType { class: u32, kind: u32 }
    #[repr(C)]
    struct HotKeyId { signature: u32, id: u32 }
    #[link(name = "Carbon", kind = "framework")]
    extern "C" {
        fn GetApplicationEventTarget() -> *mut c_void;
        fn InstallEventHandler(target: *mut c_void, handler: extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32, count: u32, events: *const EventType, data: *mut c_void, out: *mut *mut c_void) -> i32;
        fn RemoveEventHandler(handler: *mut c_void) -> i32;
        fn RegisterEventHotKey(code: u32, modifiers: u32, id: HotKeyId, target: *mut c_void, options: u32, out: *mut *mut c_void) -> i32;
        fn UnregisterEventHotKey(key: *mut c_void) -> i32;
        fn GetEventParameter(event: *mut c_void, name: u32, ty: u32, actual: *mut u32, size: u32, actual_size: *mut u32, data: *mut c_void) -> i32;
        fn GetEventKind(event: *mut c_void) -> u32;
    }
    extern "C" fn handle(_: *mut c_void, event: *mut c_void, _: *mut c_void) -> i32 {
        let mut id = HotKeyId { signature: 0, id: 0 };
        let status = unsafe { GetEventParameter(event, u32::from_be_bytes(*b"----"), u32::from_be_bytes(*b"hkid"), std::ptr::null_mut(), std::mem::size_of::<HotKeyId>() as u32, std::ptr::null_mut(), &mut id as *mut _ as *mut c_void) };
        if status != 0 || id.signature != SIGNATURE { return -9874; }
        let pressed = unsafe { GetEventKind(event) } == PRESSED;
        if let Some(cb) = CALLBACK.get() { cb(id.id, pressed); }
        0
    }
    pub struct Hotkeys { handler: *mut c_void, keys: Vec<*mut c_void> }
    impl Hotkeys {
        /// Registers the hotkey. `callback(id, pressed)` runs on the main thread.
        pub fn register(callback: fn(u32, bool)) -> Result<Self, String> {
            let _ = CALLBACK.set(callback);
            let mut handler = std::ptr::null_mut();
            let target = unsafe { GetApplicationEventTarget() };
            let class = u32::from_be_bytes(*b"keyb");
            let events = [EventType { class, kind: PRESSED }, EventType { class, kind: RELEASED }];
            let status = unsafe { InstallEventHandler(target, handle, 2, events.as_ptr(), std::ptr::null_mut(), &mut handler) };
            if status != 0 { return Err(format!("event handler error {status}")); }
            let mut keys = Vec::new();
            for (code, mods, id) in [(49, (1 << 12) | (1 << 11), PUSH_TO_TALK)] {
                let mut key = std::ptr::null_mut();
                let status = unsafe { RegisterEventHotKey(code, mods, HotKeyId { signature: SIGNATURE, id }, target, 0, &mut key) };
                if status == 0 { keys.push(key); } else { eprintln!("[leko-pill] hotkey {id} unavailable: {status}"); }
            }
            Ok(Self { handler, keys })
        }
    }
    impl Drop for Hotkeys {
        fn drop(&mut self) { unsafe { for k in &self.keys { UnregisterEventHotKey(*k); } RemoveEventHandler(self.handler); } }
    }
}
#[cfg(target_os = "macos")]
pub use shortcut::{Hotkeys, PUSH_TO_TALK as HOTKEY_PTT};
