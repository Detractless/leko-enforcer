//! The Settings page that a hold on the bar opens: its row list, sizes, keys and, on macOS,
//! its drawing. The row list is the one source for the page height, every click area and the keys.

pub mod add_model;
pub mod browse_models;
pub mod model_rows;
pub mod one_model;
pub mod page_rows;
pub mod page_sizes;
pub mod page_stack;

#[cfg(target_os = "macos")]
pub mod model_layers;
#[cfg(target_os = "macos")]
pub mod page_layers;
#[cfg(target_os = "macos")]
pub mod state_icons;
