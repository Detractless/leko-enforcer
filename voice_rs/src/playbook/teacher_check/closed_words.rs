//! The words a learned reply may use besides what the user said and what Maeve already says in
//! the dialogue file. The list is closed on purpose: the policy file's `extra_words` widen it.

/// The five live values a template may hold.
pub const LIVE_VALUES: [&str; 5] = ["local_time", "local_day", "active_rules_summary", "rule_time_left", "app_local_status"];

/// Small everyday words, kept short on purpose.
pub const CLOSED_WORDS: &[&str] = &[
    "a", "about", "after", "again", "all", "am", "an", "and", "any", "anyone", "are", "as", "ask", "at", "back", "be", "because", "before",
    "but", "by", "can", "can't", "check", "could", "couldn't", "day", "did", "didn't", "do", "does", "doesn't", "don't", "else", "for",
    "from", "get", "give", "go", "good", "got", "have", "haven't", "he", "hear", "hello", "help", "here", "hi", "how", "i", "i'd", "i'll",
    "i'm", "i've", "if", "in", "is", "isn't", "it", "it's", "just", "know", "later", "leko", "let", "let's", "like", "look", "maeve", "mac",
    "me", "mean", "more", "my", "need", "no", "not", "now", "of", "ok", "okay", "on", "one", "only", "or", "other", "our", "out", "please",
    "right", "say", "see", "she", "should", "show", "so", "some", "sorry", "sure", "tell", "thanks", "that", "that's", "the", "them", "then",
    "there", "there's", "they", "this", "time", "to", "today", "try", "up", "us", "want", "was", "we", "well", "what", "what's", "when",
    "where", "which", "who", "why", "will", "with", "won't", "would", "yes", "you", "you'd", "you'll", "you're", "you've", "your",
];

/// Verbs that say Maeve changed something. A reply is only words, so none may claim it.
pub const CLAIM_VERBS: &[&str] = &[
    "changed", "set", "blocked", "turned", "added", "removed", "enabled", "disabled", "created", "deleted", "paused", "saved", "updated",
    "switched", "unblocked", "locked", "sealed", "started", "stopped", "closed", "opened",
];

/// Who or what may be said to have done it.
pub const CLAIM_SUBJECTS: &[&str] = &["i", "i've", "i'll", "i'd", "maeve", "leko", "we", "is", "are", "was", "been", "now", "got", "has", "have"];

/// Nouns that describe an app or site from outside Leko.
pub const OUTSIDE_NOUNS: &[&str] = &[
    "app", "apps", "site", "sites", "website", "websites", "tool", "service", "platform", "program", "software", "game", "browser",
    "extension", "company", "product", "network",
];

/// Words that begin a description of something.
pub const DESCRIBING: &[&str] = &["lets", "allows", "helps", "offers", "provides", "known", "used", "designed", "built", "made"];
