//! The unified Wave 1.5 card: the shared 540 container, its icons, search box and inner scrolling
//! list as plain geometry, the body that opens every name of a long list, plus (macOS) the drawer
//! that turns a scene into Core Animation layers.

pub mod card_icons;
pub mod inner_scroll;
pub mod names_list;
pub mod search_box;
pub mod shell_layout;

#[cfg(target_os = "macos")]
pub mod shell_layers;
