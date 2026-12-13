//! The flush footer of the reply card: option cells along the card's bottom edge. Geometry,
//! words, payload and state are pure and tested headless; the layers, the text input and the
//! file picker are macOS only.

pub mod app_discovery;
pub mod layout;
pub mod mode;
pub mod payload;

#[cfg(target_os = "macos")]
pub mod footer_layers;
#[cfg(target_os = "macos")]
pub mod type_field;
#[cfg(target_os = "macos")]
pub mod upload_panel;
