//! Spoken wording that is more than a sentence lookup: phrases answered before the router, the
//! boundary replies, singular and plural counts, and clock times with their day.

pub mod boundary;
pub mod clock_words;
pub mod phrases;

pub use leko_core::seal_gate::counts;
