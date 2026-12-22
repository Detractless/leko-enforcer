//! Contrastive wording and exemption lists for the 6 allow packs, ported from commit 94bf1e8.
//! An allow pack sets aside only the block packs on its own list; it never sets aside a custom
//! website rule or the built in website check (nsfw and streaming).

use super::{PackEffect, PackWording};

const fn allow(
    id: &'static str,
    spoken: &'static str,
    rule: &'static str,
    yes: &'static str,
    no: &'static str,
    exempts: &'static [&'static str],
) -> PackWording {
    PackWording { id, spoken, effect: PackEffect::Allow, rule, yes, no, exempts }
}

/// The 6 allow packs, in catalog order.
pub const ALLOW_PACKS: [PackWording; 6] = [
    allow(
        "email",
        "email",
        "Allow email pages: webmail inboxes and private messages.",
        "Yes: the page itself is a webmail inbox, an email being read or written, or a private direct message thread, such as Gmail, Outlook, or a school mail tool.",
        "No: the page is a social feed, a news article, a store, a marketing page about an email product, or any other page that is not a personal inbox or message.",
        &["social_media"],
    ),
    allow(
        "news",
        "news",
        "Allow news pages: journalism and current events.",
        "Yes: the page itself reports or explains news and current events, such as a news article, financial news and market coverage, or an encyclopedia article with history and news details.",
        "No: the page is a store, a game, a music player, a comic reader, a social feed, a chatbot, or another page whose main purpose is not reporting.",
        &["manga_comics", "games", "music", "shopping"],
    ),
    allow(
        "work",
        "work",
        "Allow work pages: software engineering, documentation, job portals, and productivity tools.",
        "Yes: the page itself supports professional work, such as a software or AI model repository, developer documentation, a developer question and answer thread, a job listing, or a resource for focused work.",
        "No: the page is entertainment, a game, an entertainment music player unrelated to work or coding, a store, a food order page, a social feed, or a general AI chatbot.",
        &["ai_chatbots", "coding", "games", "music", "shopping", "food_delivery"],
    ),
    allow(
        "education",
        "education",
        "Allow education pages: courses, lectures, tutorials, and school portals.",
        "Yes: the page itself is for studying or teaching, such as a school or university course portal, a lecture, a tutorial, a lesson, or a homework page. Tutorials can teach programming or game development.",
        "No: the page is entertainment, a game, a music player, a store, a food order page, a social feed, or a chatbot.",
        &["coding", "games", "music", "shopping", "food_delivery"],
    ),
    allow(
        "math",
        "math",
        "Allow math pages: mathematics, statistics, proofs, and problem solving.",
        "Yes: the page itself teaches or works through mathematics or statistics, such as proofs, equations, worked problems, practice exercises, or a math lecture.",
        "No: the page only mentions numbers, prices, scores, or odds, or is a game, a music player, a store, a social feed, or news.",
        &["games", "music"],
    ),
    allow(
        "language_arts",
        "language arts",
        "Allow language arts pages: reading, writing, literature, and grammar.",
        "Yes: the page itself teaches or practices reading, writing, literature, or grammar, such as essay writing, grammar lessons, poetry, or close reading analysis.",
        "No: the page is a game, a music player or lyrics page, a store selling books, a social feed, or news.",
        &["games", "music"],
    ),
];
