//! The warm Focus the isolation worker keeps between push-to-talk turns, and its prime.

pub mod prime;
pub mod warm_focus;

pub use prime::{prime_audio, HOP};
pub use warm_focus::WarmFocus;
