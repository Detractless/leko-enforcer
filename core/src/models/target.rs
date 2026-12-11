use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DeviceAction {
    Lock,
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
            DeviceAction::Lock => "Lock Screen",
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

/// Whether a policy pack blocks pages or exempts pages from some block packs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackKind {
    Block,
    Allow,
}

/// One built-in policy pack: its id, kind, spoken name and, for an allow pack, the block packs
/// it exempts. Allow packs never exempt nsfw, streaming or custom website rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyPack {
    pub id: &'static str,
    pub kind: PackKind,
    pub spoken: &'static str,
    pub exempts: &'static [&'static str],
}

const fn block(id: &'static str, spoken: &'static str) -> PolicyPack {
    PolicyPack { id, kind: PackKind::Block, spoken, exempts: &[] }
}

const fn allow(id: &'static str, spoken: &'static str, exempts: &'static [&'static str]) -> PolicyPack {
    PolicyPack { id, kind: PackKind::Allow, spoken, exempts }
}

/// The 17 policy packs: 11 block packs, then 6 allow packs. The nsfw and streaming packs start
/// off like every other pack and no allow pack ever exempts them.
pub const POLICY_PACKS: [PolicyPack; 17] = [
    block("games", "gaming"),
    block("gambling", "gambling"),
    block("music", "music"),
    block("shopping", "shopping"),
    block("food_delivery", "food delivery"),
    block("coding", "coding"),
    block("social_media", "social media"),
    block("ai_chatbots", "AI chatbot"),
    block("manga_comics", "manga and comics"),
    block("nsfw", "adult content"),
    block("streaming", "streaming"),
    allow("email", "email", &["social_media"]),
    allow("news", "news", &["manga_comics", "games", "music", "shopping"]),
    allow("work", "work", &["ai_chatbots", "coding", "games", "music", "shopping", "food_delivery"]),
    allow("education", "education", &["coding", "games", "music", "shopping", "food_delivery"]),
    allow("math", "math", &["games", "music"]),
    allow("language_arts", "language arts", &["games", "music"]),
];

impl PolicyPack {
    /// The Title Case ladder name of this pack. `spoken` stays the lowercase phrase.
    pub fn display_name(&self) -> &'static str {
        match self.id {
            "games" => "Gaming",
            "gambling" => "Gambling",
            "music" => "Music",
            "shopping" => "Shopping",
            "food_delivery" => "Food Delivery",
            "coding" => "Coding",
            "social_media" => "Social Media",
            "ai_chatbots" => "AI Chatbots",
            "manga_comics" => "Manga and Comics",
            "nsfw" => "Adult Content",
            "streaming" => "Streaming",
            "email" => "Email",
            "news" => "News",
            "work" => "Work",
            "education" => "Education",
            "math" => "Math",
            _ => "Language Arts",
        }
    }
}

/// The catalog entry for a pack id, or None for any id outside the catalog.
pub fn policy_pack(id: &str) -> Option<&'static PolicyPack> {
    POLICY_PACKS.iter().find(|pack| pack.id == id)
}

/// True when the allow pack lists the block pack as exempt.
pub fn pack_exempts(allow_id: &str, block_id: &str) -> bool {
    policy_pack(allow_id).is_some_and(|pack| pack.kind == PackKind::Allow && pack.exempts.contains(&block_id))
}

/// The rule id a pack is saved under in rules.json.
pub fn pack_rule_id(id: &str) -> String {
    format!("pack-{id}")
}

/// The pack id a rule holds, when the rule is a pack rule written by `pack_rule`.
pub fn pack_id_of(target: &Target) -> Option<&str> {
    match target {
        Target::TopicDetectedWebsites { topics, policy_packs } if topics.is_empty() && policy_packs.len() == 1 => {
            policy_pack(&policy_packs[0]).map(|pack| pack.id)
        }
        _ => None,
    }
}
