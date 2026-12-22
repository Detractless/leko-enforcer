//! The message bar's top strip: the model button, the three dots and the X, and the lists
//! that grow the bar upward. Sizes and list state are plain; the layers draw them on macOS.

pub mod strip_lists;
pub mod strip_sizes;

#[cfg(target_os = "macos")]
pub mod strip_layers;
