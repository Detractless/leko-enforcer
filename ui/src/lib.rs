//! leko-pill as a library: the floating monochrome pill. A native AppKit panel drawn
//! with Core Animation layers; no WebView. The voice crate's tests use the same
//! controller through this library.

pub mod card;
pub mod corner_column;
pub mod daily_driver;
pub mod move_mode;
pub mod native;
pub mod native_input;
pub mod pill_probes;
pub mod state;
pub mod timer_poll;

/// Runs the probe named on the command line, or the native pill until stdin closes.
pub fn run() {
    if pill_probes::maybe_run() { return; }
    #[cfg(target_os = "macos")]
    native::app::run();
    #[cfg(not(target_os = "macos"))]
    eprintln!("[leko-pill] the native pill needs macOS; probe flags still work");
}
