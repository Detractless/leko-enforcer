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

const PILL_WIDTH: f64 = 112.0;
const PILL_HEIGHT: f64 = 30.0;
const EDGE_GAP: f64 = 6.0;
const TOP_GAP: f64 = 45.0;

pub fn clamp_pill_slot(slot: Rect, screens: &[Rect]) -> Rect {
    let offset_x = (slot.2 - PILL_WIDTH) / 2.0;
    let offset_y = (slot.3 - PILL_HEIGHT) / 2.0;
    let pill = (slot.0 + offset_x, slot.1 + offset_y, PILL_WIDTH, PILL_HEIGHT);
    let clipped = screens.iter().map(|s| {
        let area = (s.0 + EDGE_GAP, s.1 + TOP_GAP,
            (s.2 - 2.0 * EDGE_GAP).max(0.0), (s.3 - TOP_GAP - EDGE_GAP).max(0.0));
        clamp(pill, area)
    }).min_by(|a, b| {
        let dist = |r: &Rect| (r.0 - pill.0).powi(2) + (r.1 - pill.1).powi(2);
        dist(a).total_cmp(&dist(b))
    }).unwrap_or(pill);
    (clipped.0 - offset_x, clipped.1 - offset_y, slot.2, slot.3)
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

/// One keyboard move step of 10 points, kept on screen. Cancel and interrupt go back to `start`.
pub fn key_step(slot: Rect, start: Rect, key: &str, screens: &[Rect]) -> Rect {
    if key == "cancel" || key == "interrupt" { return start; }
    let (dx, dy) = match key { "left" => (-10.0, 0.0), "right" => (10.0, 0.0), "up" => (0.0, -10.0), "down" => (0.0, 10.0), _ => (0.0, 0.0) };
    clamp_pill_slot((slot.0 + dx, slot.1 + dy, slot.2, slot.3), screens)
}

/// The slot while dragging: where it started plus how far the mouse moved, kept on screen.
pub fn drag_slot(from: Rect, start: (f64, f64), mouse: (f64, f64), screens: &[Rect]) -> Rect {
    clamp_pill_slot((from.0 + mouse.0 - start.0, from.1 + mouse.1 - start.1, from.2, from.3), screens)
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

pub fn card_frame(slot: Rect, size: Rect, screen: Rect) -> (Rect, &'static str) {
    let center_x = slot.0 + slot.2 / 2.0 - size.2 / 2.0;
    let centered = center_x >= screen.0 && center_x + size.2 <= screen.0 + screen.2;
    let right = slot.0 + slot.2 / 2.0 >= screen.0 + screen.2 / 2.0;
    let top = slot.1 + slot.3 / 2.0 < screen.1 + screen.3 / 2.0;
    let anchor = match (top, centered, right) {
        (true, true, _) => "top-center", (false, true, _) => "bottom-center",
        (true, false, true) => "top-right", (true, false, false) => "top-left",
        (false, false, true) => "bottom-right", (false, false, false) => "bottom-left",
    };
    let x = if centered { center_x } else if right { slot.0 + slot.2 - size.2 } else { slot.0 };
    let inset = crate::card::CAPSULE_INSET;
    let y = if top { slot.1 - inset } else { slot.1 + slot.3 + inset - size.3 };
    ((x, y, size.2, size.3), anchor)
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
        let compact = clamp((-100.0, 850.0, 160.0, 120.0), (0.0, 0.0, 1000.0, 900.0));
        assert_eq!(compact, (0.0, 780.0, 160.0, 120.0));
        let slot = (compact.0, compact.1 + 44.0, 160.0, 32.0);
        let (card, _) = card_frame(slot, (0.0, 0.0, 380.0, 260.0), (0.0, 0.0, 1000.0, 900.0));
        assert_eq!(slot.0, card.0);
        assert_eq!(compact.1 + compact.3, card.1 + card.3);
    }
    #[test]
    fn visible_pill_has_equal_side_and_bottom_gaps_without_moving_top() {
        let screen = [(0.0, 0.0, 1710.0, 1107.0)];
        let rect = (0.0, 0.0, 160.0, 120.0);
        let left = clamp_pill_window((-100.0, 300.0, rect.2, rect.3), "bottom-center", &screen);
        let right = clamp_pill_window((1800.0, 300.0, rect.2, rect.3), "bottom-center", &screen);
        let top = clamp_pill_window((500.0, -100.0, rect.2, rect.3), "bottom-center", &screen);
        let bottom = clamp_pill_window((500.0, 1200.0, rect.2, rect.3), "bottom-center", &screen);
        assert_eq!(left.0 + 24.0, 6.0);
        assert_eq!(1710.0 - (right.0 + 24.0 + 112.0), 6.0);
        assert_eq!(top.1 + 45.0, 45.0);
        assert_eq!(1107.0 - (bottom.1 + 45.0 + 30.0), 6.0);
    }

    #[test]
    fn edge_clamp_tracks_pill_in_expanded_card_and_restores_position() {
        let screen = [(0.0, 0.0, 1710.0, 1107.0)];
        for anchor in ["top-left", "bottom-right", "bottom-center"] {
            let moved = clamp_pill_window((1800.0, 1200.0, 380.0, 292.0), anchor, &screen);
            let slot = crate::card::pill_slot_rect(anchor, moved);
            assert_eq!(1710.0 - (slot.0 + 24.0 + 112.0), 6.0);
            assert_eq!(1107.0 - (slot.1 + 1.0 + 30.0), 6.0);
            assert_eq!(clamp_pill_slot(slot, &screen), slot);
        }
    }

    #[test]
    fn card_centers_when_space_permits() {
        let screen = (0.0, 0.0, 1000.0, 900.0);
        for (y, expected) in [(700.0, "bottom-center"), (44.0, "top-center")] {
            let slot = (420.0, y, 160.0, 32.0);
            let (card, anchor) = card_frame(slot, (0.0, 0.0, 380.0, 292.0), screen);
            assert_eq!(anchor, expected);
            assert_eq!(card.0 + card.2 / 2.0, slot.0 + slot.2 / 2.0);
        }
    }
    #[test]
    fn legacy_position_preserves_pill_location() {
        let path = std::env::temp_dir().join(format!("leko-legacy-position-{}.json", std::process::id()));
        std::fs::write(&path, "[200,300]").unwrap();
        let rect = restore_displays(&path, (0.0, 0.0, 160.0, 120.0), &[(0.0, 0.0, 1000.0, 900.0)]);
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
    fn secondary_displays_and_removal_keep_pill_visible() {
        let screens = [(0.0, 0.0, 1000.0, 900.0), (-800.0, 0.0, 800.0, 900.0)];
        let secondary = (-700.0, 200.0, 160.0, 56.0);
        assert_eq!(clamp_displays(secondary, &screens), secondary);
        assert_eq!(clamp_displays(secondary, &screens[..1]).0, 0.0);
    }
    #[test]
    fn card_opens_toward_available_screen_space() {
        let screen = (0.0, 0.0, 1000.0, 900.0);
        let slot = (0.0, 44.0, 160.0, 32.0);
        let (frame, anchor) = card_frame(slot, (0.0, 0.0, 380.0, 260.0), screen);
        assert_eq!(anchor, "top-left");
        assert_eq!(frame, (0.0, 0.0, 380.0, 260.0));
    }
    #[test]
    fn saved_position_restores_on_available_display() {
        let path = std::env::temp_dir().join(format!("leko-move-test-{}.json", std::process::id()));
        save(&path, (3000.0, 500.0, 160.0, 56.0)).unwrap();
        assert_eq!(restore_displays(&path, (0.0, 0.0, 160.0, 56.0), &[(0.0, 0.0, 1000.0, 900.0)]), (858.0, 500.0, 160.0, 56.0));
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

/// Global hotkeys through Carbon: id 1 is the move shortcut (Command+Shift+Option+M, on
/// release) and id 2 is push to talk (Control+Option+Space, press and release). Carbon
/// calls the handler on the main thread from the app run loop, so nothing polls.
#[cfg(target_os = "macos")]
mod shortcut {
    use std::ffi::c_void;
    use std::sync::OnceLock;
    pub const MOVE: u32 = 1;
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
        /// Registers both hotkeys. `callback(id, pressed)` runs on the main thread.
        pub fn register(callback: fn(u32, bool)) -> Result<Self, String> {
            let _ = CALLBACK.set(callback);
            let mut handler = std::ptr::null_mut();
            let target = unsafe { GetApplicationEventTarget() };
            let class = u32::from_be_bytes(*b"keyb");
            let events = [EventType { class, kind: PRESSED }, EventType { class, kind: RELEASED }];
            let status = unsafe { InstallEventHandler(target, handle, 2, events.as_ptr(), std::ptr::null_mut(), &mut handler) };
            if status != 0 { return Err(format!("event handler error {status}")); }
            let mut keys = Vec::new();
            for (code, mods, id) in [(46, (1 << 8) | (1 << 9) | (1 << 11), MOVE), (49, (1 << 12) | (1 << 11), PUSH_TO_TALK)] {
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
pub use shortcut::{Hotkeys, MOVE as HOTKEY_MOVE, PUSH_TO_TALK as HOTKEY_PTT};
