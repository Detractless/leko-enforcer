//! The message bar's top strip: the model button, the shade of a hold, and the lists
//! that grow the bar upward. Sizes and list state are plain; the layers draw them on macOS.

pub mod local_pick;
pub mod model_states;
pub mod strip_lists;
pub mod strip_sizes;

#[cfg(test)]
mod strip_shown_tests;
#[cfg(target_os = "macos")]
pub mod wide_bar;
#[cfg(target_os = "macos")]
pub mod models_icons;
#[cfg(target_os = "macos")]
pub mod strip_layers;
