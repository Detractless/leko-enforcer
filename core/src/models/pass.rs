use serde::{Deserialize, Serialize};

use crate::models::verifier_spec::CustomVerifierSpec;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum PassRequirement {
    PhysicalPass,
    MentalPass,
    CountdownPass { wait_seconds: u64 },
    TypingPass,
    CustomVerifier(CustomVerifierSpec),
    EngagementPass { targets: Vec<String>, required_seconds: u64 },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PassLength {
    TimedPass { minutes: u32 },
    RestOfDayPass,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum PassCap {
    LimitedPasses { max_per_window: u32 },
    UnlimitedPasses,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Pass {
    NoPass,
    EarnPass {
        requirement: PassRequirement,
        length: PassLength,
        cap: PassCap,
    },
}

impl PassRequirement {
    /// The Title Case ladder name of this pass requirement.
    pub fn display_name(&self) -> &'static str {
        match self {
            PassRequirement::PhysicalPass => "Physical Pass",
            PassRequirement::MentalPass => "Mental Pass",
            PassRequirement::CountdownPass { .. } => "Countdown Pass",
            PassRequirement::TypingPass => "Typing Pass",
            PassRequirement::CustomVerifier(_) => "Custom Verifier Pass",
            PassRequirement::EngagementPass { .. } => "Engagement Pass",
        }
    }
}

impl PassLength {
    /// The Title Case ladder name of this pass length.
    pub fn display_name(&self) -> &'static str {
        match self {
            PassLength::TimedPass { .. } => "Timed Pass",
            PassLength::RestOfDayPass => "Rest-Of-Day Pass",
        }
    }
}

impl PassCap {
    /// The Title Case ladder name of this pass cap.
    pub fn display_name(&self) -> &'static str {
        match self {
            PassCap::LimitedPasses { .. } => "Limited Passes",
            PassCap::UnlimitedPasses => "Unlimited Passes",
        }
    }
}

impl Pass {
    /// The Title Case ladder name of this kind of pass.
    pub fn display_name(&self) -> &'static str {
        match self {
            Pass::NoPass => "No Pass",
            Pass::EarnPass { .. } => "Earn Pass",
        }
    }
}

impl Default for Pass {
    fn default() -> Self {
        Pass::NoPass
    }
}
