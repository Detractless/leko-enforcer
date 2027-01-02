//! The window: serving the page, answering its requests, reloading it and checking it.

pub mod live_reload;
pub mod page_files;
pub mod window_requests;

#[cfg(target_os = "macos")]
mod mac_glass;
#[cfg(target_os = "macos")]
mod mac_menu;
#[cfg(target_os = "macos")]
pub mod open_window;
#[cfg(target_os = "macos")]
mod self_check;
