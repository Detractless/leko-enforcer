//! The teacher reply checker: the gate a learned reply line passes before it can be spoken.

pub mod closed_words;
pub mod teacher_reply_check;

pub use closed_words::LIVE_VALUES;
pub use teacher_reply_check::{check_line, tokens, Reject};
