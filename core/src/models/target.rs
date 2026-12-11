use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DeviceAction {
    /// Stored and spoken as "lock"; "lock_screen" is read too.
    #[serde(rename = "lock", alias = "lock_screen")]
    LockScreen,
    Logoff,
    Restart,
    Shutdown,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Target {
    SpecificApps { apps: Vec<String> },
    AllowOnlyApps { allowed_apps: Vec<String> },
    SpecificWebsites { sites: Vec<String> },
    TopicDetectedWebsites { topics: Vec<String>, policy_packs: Vec<String> },
    AllowOnlyWebsites { allowed_sites: Vec<String>, allowed_topics: Vec<String> },
    WholeDevice { action: DeviceAction },
    /// A free-text website rule the daemon scores with GLiDE. The app enforcer ignores it.
    /// The descriptions, when set, replace the Yes and No option text for this rule only.
    CustomWebsiteRule {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        yes_description: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        no_description: Option<String>,
    },
}

impl DeviceAction {
    /// The Title Case ladder name of this device action.
    pub fn display_name(&self) -> &'static str {
        match self {
            DeviceAction::LockScreen => "Lock Screen",
            DeviceAction::Logoff => "Log Off",
            DeviceAction::Restart => "Restart",
            DeviceAction::Shutdown => "Shut Down",
        }
    }
}

impl Target {
    pub fn is_whole_device(&self) -> bool {
        matches!(self, Target::WholeDevice { .. })
    }

    /// The Title Case ladder name of this kind of target.
    pub fn display_name(&self) -> &'static str {
        match self {
            Target::SpecificApps { .. } => "Specific Apps",
            Target::AllowOnlyApps { .. } => "Allow-Only Apps",
            Target::SpecificWebsites { .. } => "Specific Websites",
            Target::TopicDetectedWebsites { .. } => "Topic-Detected Websites",
            Target::AllowOnlyWebsites { .. } => "Allow-Only Websites",
            Target::WholeDevice { .. } => "Whole Device",
            Target::CustomWebsiteRule { .. } => "Custom Website Rule",
        }
    }
}
