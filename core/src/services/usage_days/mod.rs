//! The per-day usage record: one JSON file per local day, kept 35 days.

pub mod atomic_write;
pub mod day_record;
pub mod day_store;

pub use atomic_write::{write_atomic, write_atomic_with};
pub use day_record::{normalize_domain, AppDay, DayFile, SiteDay};
pub use day_store::{days_dir, DayStore, DayTick, KEEP_DAYS};
