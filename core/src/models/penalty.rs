use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Penalty {
    ForceClosePenalty,
    ForceMinimize,
}

impl Default for Penalty {
    fn default() -> Self {
        Penalty::ForceClosePenalty
    }
}

impl Penalty {
    /// The Title Case ladder name of this penalty.
    pub fn display_name(&self) -> &'static str {
        match self {
            Penalty::ForceClosePenalty => "Force Close Penalty",
            Penalty::ForceMinimize => "Force Minimize Penalty",
        }
    }
}
