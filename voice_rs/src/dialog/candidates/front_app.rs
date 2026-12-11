//! Is a known browser the app in front? The answer comes from `leko_platform_macos::frontmost()`.
//! A test may replace the answer for its own thread, so nothing depends on what is really in front.

use std::cell::RefCell;

use leko_core::enforcement::browser_guard::browser_by_bundle_id;

thread_local! {
    static FORCED: RefCell<Option<Option<String>>> = const { RefCell::new(None) };
}

/// Keeps the forced front app in place until it is dropped.
pub struct Forced;

impl Drop for Forced {
    fn drop(&mut self) {
        FORCED.with(|forced| *forced.borrow_mut() = None);
    }
}

/// For tests: on this thread the front app is `bundle` (None for no app) until the guard drops.
pub fn force(bundle: Option<&str>) -> Forced {
    FORCED.with(|forced| *forced.borrow_mut() = Some(bundle.map(str::to_string)));
    Forced
}

#[cfg(target_os = "macos")]
fn real_bundle() -> Option<String> {
    leko_platform_macos::frontmost().ok().flatten().and_then(|app| app.bundle)
}

#[cfg(not(target_os = "macos"))]
fn real_bundle() -> Option<String> {
    None
}

/// The bundle id of the front app, when it can be told.
fn bundle() -> Option<String> {
    match FORCED.with(|forced| forced.borrow().clone()) {
        Some(bundle) => bundle,
        None => real_bundle(),
    }
}

/// True when the front app is one of the browsers Leko knows.
pub fn browser_in_front() -> bool {
    bundle().is_some_and(|id| browser_by_bundle_id(&id).is_some())
}
