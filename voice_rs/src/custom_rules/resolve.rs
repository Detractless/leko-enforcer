//! Reads a spoken sentence: its verb, the pack it names on whole words, whether it names an
//! always on safety filter, and the words left once verbs and filler are gone.

use crate::seal_gate::rule_match::has_any;

/// The change a sentence asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    Block,
    Allow,
    On,
    Off,
    Remove,
}

/// What a sentence with a verb asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Intent {
    /// Save a custom website rule about this topic (empty when no topic was said).
    Create(String),
    /// Names the adult content or streaming filter, which always stays on.
    HardSafety,
    /// One catalog pack and the verb said with it.
    Pack { id: &'static str, verb: Verb },
    /// More than one pack in one sentence; nothing changes.
    ManyPacks(Vec<&'static str>),
    /// Says "pack" or "category" but names no pack in the catalog.
    UnknownPack,
    /// Turns a custom rule on or off or removes it. `explicit` is true when "custom" was said.
    Rule { verb: Verb, object: Vec<String>, explicit: bool },
}

const REMOVE: &[&str] = &["remove", "delete"];
const OFF: &[&str] = &["turn off", "switch off", "disable", "pause", "stop blocking"];
const ON: &[&str] = &["enable", "turn on", "switch on", "resume"];
const ALLOW: &[&str] = &["allow", "permit"];
const BLOCK: &[&str] = &["block"];

/// Spoken names and synonyms for each pack, matched as whole words.
const PACK_NAMES: &[(&str, &[&str])] = &[
    ("games", &["gaming", "games", "game", "video games"]),
    ("gambling", &["gambling", "betting", "casino", "casinos", "sports betting"]),
    ("music", &["music"]),
    ("shopping", &["shopping"]),
    ("food_delivery", &["food delivery"]),
    ("coding", &["coding", "programming"]),
    ("social_media", &["social media"]),
    ("ai_chatbots", &["ai chatbot", "ai chatbots", "chatbot", "chatbots", "ai chat"]),
    ("manga_comics", &["manga", "comics", "webtoons"]),
    ("email", &["email"]),
    ("news", &["news"]),
    ("work", &["work"]),
    ("education", &["education", "educational"]),
    ("math", &["math"]),
    ("language_arts", &["language arts"]),
];

/// Everyday words that only name a pack next to a pack word below.
const COMMON: &[&str] = &["work", "email", "news", "math", "music"];
const PACK_WORDS: &[&str] = &["sites", "websites", "site", "website", "pack", "packs", "category", "categories"];
const PACK_ONLY: &[&str] = &["pack", "packs", "category", "categories"];

/// Words that make a sentence name an always on safety filter.
const HARD_CORE: &[&str] = &["adult", "nsfw", "porn", "pornography", "explicit", "streaming"];
const HARD_EXTRA: &[&str] = &["content", "video", "videos", "material"];

/// Verb and filler words dropped before matching a rule by its topic.
const FILLER: &[&str] = &[
    "turn", "switch", "off", "on", "disable", "pause", "stop", "blocking", "remove", "delete", "enable", "resume",
    "allow", "permit", "block", "the", "my", "a", "an", "that", "this", "it", "please", "rule", "rules", "custom",
    "pack", "category", "filter", "website", "websites", "site", "sites", "about", "for", "me", "can", "you", "i",
    "want", "to", "now", "of",
];

/// Words that mark a sentence as creating a custom rule.
const CREATE_MARKS: &[&str] = &["about", "custom"];

/// The verb a sentence uses, strongest first: remove, off, on, allow, then block.
pub fn verb(said: &[String]) -> Option<Verb> {
    [(REMOVE, Verb::Remove), (OFF, Verb::Off), (ON, Verb::On), (ALLOW, Verb::Allow), (BLOCK, Verb::Block)]
        .into_iter()
        .find(|(keywords, _)| has_any(said, keywords))
        .map(|(_, verb)| verb)
}

/// The words left once verbs and filler words are dropped.
pub fn object(said: &[String]) -> Vec<String> {
    said.iter().filter(|word| !FILLER.contains(&word.as_str())).cloned().collect()
}

/// Every catalog pack the sentence names on whole words. Common words count only next to a
/// pack word such as "sites" or "pack", except "block music".
pub fn named_packs(said: &[String], verb: Verb) -> Vec<&'static str> {
    PACK_NAMES
        .iter()
        .filter(|(id, names)| {
            let common = COMMON.contains(id);
            has_any(said, names) && (!common || has_any(said, PACK_WORDS) || (*id == "music" && verb == Verb::Block))
        })
        .map(|(id, _)| *id)
        .collect()
}

/// True when the object names only an always on safety filter, such as "adult content".
fn names_hard_safety(object: &[String], verb: Verb) -> bool {
    let core = object.iter().any(|word| HARD_CORE.contains(&word.as_str()));
    if verb == Verb::Allow {
        return core;
    }
    core && object.iter().all(|word| HARD_CORE.contains(&word.as_str()) || HARD_EXTRA.contains(&word.as_str()))
}

/// The topic words of a spoken custom rule: what follows "about", else "block", else "for".
pub fn topic(said: &[String]) -> String {
    let start = ["about", "block", "for"]
        .iter()
        .find_map(|mark| said.iter().rposition(|word| word == mark))
        .map_or(said.len(), |index| index + 1);
    let lead = ["websites", "sites", "pages", "about", "the", "any", "all", "anything"];
    let tail = ["please", "websites", "sites", "pages"];
    let mut kept: Vec<&str> = said[start..].iter().map(String::as_str).collect();
    while kept.first().is_some_and(|word| lead.contains(word)) {
        kept.remove(0);
    }
    while kept.last().is_some_and(|word| tail.contains(word)) {
        kept.pop();
    }
    kept.join(" ")
}

/// What a sentence asks for, or None when it is not a custom rule or pack phrase.
pub fn parse(said: &[String], verb: Option<Verb>) -> Option<Intent> {
    let wants_add = has_any(said, &["add"]) && has_any(said, &["custom"]);
    let creating = matches!(verb, Some(Verb::Block)) && has_any(said, CREATE_MARKS);
    if (creating || wants_add) && !matches!(verb, Some(Verb::Remove | Verb::Off | Verb::On)) {
        return Some(Intent::Create(topic(said)));
    }
    let verb = verb?;
    let object = object(said);
    if names_hard_safety(&object, verb) {
        return Some(Intent::HardSafety);
    }
    let packs = named_packs(said, verb);
    match packs.len() {
        0 if has_any(said, PACK_ONLY) => Some(Intent::UnknownPack),
        0 if matches!(verb, Verb::Off | Verb::On | Verb::Remove) => {
            Some(Intent::Rule { verb, object, explicit: has_any(said, &["custom"]) })
        }
        0 => None,
        1 => Some(Intent::Pack { id: packs[0], verb }),
        _ => Some(Intent::ManyPacks(packs)),
    }
}
