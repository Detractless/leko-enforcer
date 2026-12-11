//! The policy pack catalog: the 17 built-in packs, their ladder names and the allow pack edit key.

use crate::models::target::Target;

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

/// The queued-edit key that turns an allow pack on. New edits are still written as `allow_pack`;
/// `allow_policy_pack` is read the same way.
pub const ALLOW_PACK_KEY: &str = "allow_pack";

/// True for either spelling of the allow pack edit key.
pub fn is_allow_pack_key(key: &str) -> bool {
    key == ALLOW_PACK_KEY || key == "allow_policy_pack"
}
