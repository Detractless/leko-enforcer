//! Is a known browser the app in front? The answer comes from `leko_platform_macos::frontmost()`.
//! A test may replace the answer for its own thread, so nothing depends on what is really in front.

use std::cell::RefCell;
use std::sync::Mutex;

use leko_core::enforcement::browser_guard::browser_by_bundle_id;

thread_local! {
    static FORCED: RefCell<Option<Option<String>>> = const { RefCell::new(None) };
    static BEHIND: RefCell<Option<String>> = const { RefCell::new(None) };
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

/// The last app in front that was not the pill, kept while the pill itself is in front.
static BEHIND_PILL: Mutex<Option<String>> = Mutex::new(None);

fn is_pill(bundle: &str) -> bool {
    bundle.starts_with("com.leko.")
}

/// For tests: on this thread the pill is in front, with `behind` the app that was in front before it.
pub fn force_behind_pill(behind: &str) -> Forced {
    BEHIND.with(|slot| *slot.borrow_mut() = Some(behind.to_string()));
    force(Some("com.leko.pill"))
}

/// The front app's bundle, looking through the pill: the pill taking the front right after a
/// browser still leaves that browser as the app in front.
fn through_pill(front: Option<String>, forced: bool) -> Option<String> {
    let front = front?;
    if !is_pill(&front) {
        if !forced {
            *BEHIND_PILL.lock().unwrap_or_else(|e| e.into_inner()) = Some(front.clone());
        }
        return Some(front);
    }
    match forced {
        true => BEHIND.with(|slot| slot.borrow().clone()),
        false => BEHIND_PILL.lock().unwrap_or_else(|e| e.into_inner()).clone(),
    }
}

/// The bundle id of the front app, when it can be told.
fn bundle() -> Option<String> {
    match FORCED.with(|forced| forced.borrow().clone()) {
        Some(bundle) => through_pill(bundle, true),
        None => through_pill(real_bundle(), false),
    }
}

/// True when the front app is one of the browsers Leko knows.
pub fn browser_in_front() -> bool {
    bundle().is_some_and(|id| browser_by_bundle_id(&id).is_some())
}
