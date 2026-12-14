//! The usage clock: one place that credits each enforce tick to the rule counters and the day
//! files, and decides when they reach the disk.

pub mod daemon_site;
pub mod screen_lock;
pub mod tick_credit;
pub mod tick_recorder;
pub mod write_gate;

pub use tick_recorder::UsageClock;
