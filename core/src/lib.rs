//! Leko native core: canonical 5-pillar rules with deterministic evaluators.
//! Pure logic takes an injected clock; only io::SystemClock reads the real time.

pub mod app_catalog;
pub mod clock;
pub mod domain;
pub mod countdowns {
    pub use crate::domain::{
        compute_countdowns, rule_countdowns, sort_countdowns, CountdownItem, CountdownsReport,
    };
}

#[path = "domain/enforcement_bridge/mod.rs"]
pub mod enforcement;
pub mod error;
pub mod io;
pub mod model_catalog;
pub mod models;
/// Changes to saved rules, each sent through the seal check and saved under one lock.
pub mod seal_gate {
    pub mod counts;
    pub mod gated_change;
    pub mod pomodoro_start;
    pub mod rule_replace;
    pub mod unlock_start;
}
pub mod services;
pub mod store;
pub use store::spec_lock;

pub use clock::{Clock, FixedClock, Moment};
pub use error::{CoreError, CoreResult};
pub use models::TechnologyManagementRule;
