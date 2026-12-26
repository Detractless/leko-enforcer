//! The pill at rest: one 55 by 55 box carrying its mark, the same in every state, that opens the
//! bar on a click and moves on a drag. Its measures, its picture and its saved spot live here,
//! and so does the grow that turns the pill into the bar and back.

#[cfg(target_os = "macos")]
pub mod grow_layers;
pub mod grow_steps;
#[cfg(target_os = "macos")]
pub mod pill_draw;
pub mod pill_sizes;
pub mod saved_spot;

#[cfg(all(test, target_os = "macos"))]
mod pill_press_tests;
