//! The native AppKit pill. Pure logic (controller, card flow, palette) builds on every
//! platform for tests; the window, layers and app loop are macOS only. Probes live in
//! crate::pill_probes.

pub mod card_flow;
pub mod controller;
pub mod footer;
pub mod inline_rules;
pub mod model_strip;
pub mod palette;
pub mod reveal;
pub mod rest_pill;
pub mod settings_pages;
pub mod term_hints;
pub mod thread;

#[cfg(target_os = "macos")]
pub mod app;
#[cfg(target_os = "macos")]
pub mod card_layers;
#[cfg(target_os = "macos")]
pub mod panel;
#[cfg(target_os = "macos")]
pub mod pill_layers;
#[cfg(target_os = "macos")]
pub mod icon_paths { pub mod path_data; }

use std::io::Write;
use std::path::PathBuf;

/// (x, y, width, height) in global top-left coordinates.
pub type Rect = (f64, f64, f64, f64);

/// Milliseconds since the pill started, the controller clock.
pub fn now_ms() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64() * 1000.0
}

/// Leko's support folder. `LEKO_PILL_SUPPORT_DIR` points tests at a scratch folder.
pub fn support_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("LEKO_PILL_SUPPORT_DIR") { return PathBuf::from(dir); }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join("Library/Application Support/Leko")
}

/// One line to leko-voice on stdout.
pub fn emit(action: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{{\"action\":\"{action}\"}}");
    let _ = out.flush();
}

/// One ready-made JSON line to leko-voice (a footer answer).
pub fn emit_line(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

/// Sends a pill action through pill-actions.json (written whole, then renamed) and stdout.
pub fn write_action(action: &str) {
    let dir = support_dir();
    let _ = std::fs::create_dir_all(&dir);
    let temp = dir.join(".pill-actions.tmp");
    if std::fs::write(&temp, format!("{{\"action\":\"{action}\"}}")).is_ok() {
        let _ = std::fs::rename(&temp, dir.join("pill-actions.json"));
    }
    emit(action);
}

/// Frame period while something animates.
pub const FRAME_MS: f64 = 33.0;

/// When the app loop must wake next: a controller deadline, the next frame while
/// animating, or the next button check while a hold is active. None means sleep.
pub fn next_wake(ctrl: &controller::Controller, now: f64) -> Option<f64> {
    let mut next = ctrl.next_deadline();
    // An opening or folding list is redrawn twice as often, so its short move looks smooth.
    let frame = if ctrl.thread.menu.moving() { thread::corner_menu::LIST_FRAME_MS } else { FRAME_MS };
    // The shade of a hold on the bar is redrawn as often as a moving list.
    let frame = if ctrl.thread.menu.hold.active(now) { thread::corner_menu::LIST_FRAME_MS } else { frame };
    if ctrl.animating() || ctrl.thread.menu.hold.active(now) { next = Some(next.map_or(now + frame, |x| x.min(now + frame))); }
    if ctrl.form_waiting() { let at = now + 100.0; next = Some(next.map_or(at, |x| x.min(at))); }
    // The "Link copied" sign ends at its time, with no move of the pointer.
    let copied = ctrl.thread.menu.lists.one.copied_until;
    if copied > 0.0 { next = Some(next.map_or(copied, |x| x.min(copied))); }
    // "Sure?" turns back into "Remove" at its time.
    if let Some(at) = ctrl.thread.menu.lists.one.armed { let end = at + settings_pages::one_model::option_rows::SURE_LIFE_MS; next = Some(next.map_or(end, |x| x.min(end))); }
    if ctrl.hold_active() { let at = now + controller::WATCHDOG_MS; next = Some(next.map_or(at, |x| x.min(at))); }
    next
}

/// True when `p` is inside `r`.
pub fn inside(r: Rect, p: (f64, f64)) -> bool { p.0 >= r.0 && p.0 < r.0 + r.2 && p.1 >= r.1 && p.1 < r.1 + r.3 }

/// Whether the panel takes clicks. Everywhere else clicks pass through to the apps behind.
pub fn takes_clicks(in_slot: bool, holding: bool, dragging: bool, in_card: bool) -> bool {
    in_slot || holding || dragging || in_card
}

#[cfg(target_os = "macos")]
extern "C" {
    fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
}

/// Hands freed heap pages back to the system, so a closed card leaves no dirty memory behind.
#[cfg(target_os = "macos")]
pub fn return_free_memory() {
    // SAFETY: a null zone asks every malloc zone to release free pages; goal 0 means all of them.
    unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
}
