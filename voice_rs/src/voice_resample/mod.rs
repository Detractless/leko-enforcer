//! Mic audio to 16 kHz ([`stream_resampler`]) and the Kroko hand off pad ([`kroko_pad`]).

pub mod kroko_pad;
pub mod stream_resampler;

pub use kroko_pad::{pad_for_kroko, PAD_SAMPLES};
pub use stream_resampler::{StreamResampler, TARGET_RATE};
