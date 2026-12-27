//! What one sentence says about a block: its target and its length.

pub mod length_slot;
pub mod target_slot;

pub use length_slot::{denies_always, read_span, say_span, says_always, Span};
pub use target_slot::{read_aim, Aim};
