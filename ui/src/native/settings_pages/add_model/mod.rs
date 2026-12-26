//! The "Add model" page of the Models page: its rows, what the bar knows of each download, and
//! the drawing. A sub-folder because `settings_pages` holds as many files as a folder may.

pub mod add_rows;
#[cfg(target_os = "macos")]
pub mod add_layers;
#[cfg(target_os = "macos")]
pub mod add_pill;
pub mod fetch_state;
#[cfg(target_os = "macos")]
pub mod hint_layers;
pub mod form;
