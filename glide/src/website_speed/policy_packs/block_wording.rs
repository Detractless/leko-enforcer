//! Contrastive wording for the 11 block packs, ported from the gate, intent and boundary trees at
//! commit 94bf1e8. The Yes text says what counts; the No text names what looks similar but does
//! not count, so the old boundary exemptions now live in the No option.

use super::{PackEffect, PackWording};

const fn block(id: &'static str, spoken: &'static str, rule: &'static str, yes: &'static str, no: &'static str) -> PackWording {
    PackWording { id, spoken, effect: PackEffect::Block, rule, yes, no, exempts: &[] }
}

/// The 11 block packs, in catalog order.
pub const BLOCK_PACKS: [PackWording; 11] = [
    block(
        "games",
        "gaming",
        "Block video game pages: playing, buying, downloading, or watching video games and gameplay streams.",
        "Yes: the page itself lets you play, buy, download, or watch video games or gameplay livestreams, such as a browser game portal, game store, game launcher, or gaming stream.",
        "No: the page is news, a review, a guide, a wiki, a game development tutorial, a course, or game theory about games, or a casino or betting site, so it does not itself offer a game to play or watch.",
    ),
    block(
        "gambling",
        "gambling",
        "Block gambling pages: casinos, slots, poker, lotteries, and sports betting.",
        "Yes: the page itself offers betting or gambling for money or prizes, such as an online casino, slots, a poker room, a sportsbook, a lottery, or a sweepstakes casino with deposits or bonuses.",
        "No: the page is news, regulation reporting, a review, a guide, a wiki, research, or addiction support about gambling, or a video game with no real money betting.",
    ),
    block(
        "music",
        "music",
        "Block music pages: listening to, streaming, or generating songs.",
        "Yes: the page itself plays, streams, or generates music, such as a music streaming service, a song or album player, a playlist, or an AI song generator.",
        "No: the page is news, a review, a music theory lesson, music history, a wiki or encyclopedia article about music, a video game, or a video or TV streaming service.",
    ),
    block(
        "shopping",
        "shopping",
        "Block online shopping pages: stores and marketplaces where you buy products.",
        "Yes: the page itself sells products to buy, such as an online store, a marketplace, a product listing, a shopping cart, a checkout, or a deals page.",
        "No: the page is a product review, a buying guide, price research, news, a wiki, a store's help or customer service page about orders and returns, or a job or freelance marketplace.",
    ),
    block(
        "food_delivery",
        "food delivery",
        "Block food delivery pages: ordering takeout or fast food for delivery or pickup.",
        "Yes: the page itself lets you order food or meals for delivery or pickup, such as a food delivery app, a restaurant ordering menu, or a fast food order page.",
        "No: the page is a recipe, a cooking guide, a nutrition or food science article, a restaurant review, food news, or a wiki about food.",
    ),
    block(
        "coding",
        "coding",
        "Block coding pages: source code, software repositories, developer questions and answers, and AI model development.",
        "Yes: the page itself is for reading or writing code or building software or AI models, such as a code repository, a model card or model hub, a developer question and answer thread, or a forum or community thread where people discuss code, repositories, or training and fine tuning AI models.",
        "No: the page is general news, a tech news article, an opinion piece, a review, or a wiki about software or tech companies, an AI chatbot, or a social feed that is not about code.",
    ),
    block(
        "social_media",
        "social media",
        "Block social media pages: feeds, timelines, and posts on social networks and forums.",
        "Yes: the page itself is a social network or forum feed, timeline, profile, or post thread to scroll, such as Instagram, Facebook, X, TikTok, Threads, LinkedIn, or Reddit.",
        "No: the page is a news article, a review, a guide, or a wiki about social media, a company help page, a technical question and answer site, developer documentation or a code-help community, an email inbox, or a private direct message.",
    ),
    block(
        "ai_chatbots",
        "AI chatbot",
        "Block AI chatbot pages: live chat with an AI assistant or AI character.",
        "Yes: the page itself is a chat window to talk with an AI assistant or AI character, such as ChatGPT, Claude, Gemini, or Character.AI.",
        "No: the page is news, a review, a guide, or a wiki about AI, technical documentation, a model card or model weights download, or a research paper.",
    ),
    block(
        "manga_comics",
        "manga and comics",
        "Block manga and comics pages: reading manga, manhwa, webtoons, or comic chapters online.",
        "Yes: the page itself lets you read manga, manhwa, webtoon, or comic chapters, or browse a comic reading library, such as MangaDex, Webtoon, or a scans site.",
        "No: the page is news, a review, a guide, or a wiki or encyclopedia article about manga or comics, or a store selling printed books.",
    ),
    block(
        "nsfw",
        "adult content",
        "Block adult content pages: sexually explicit, pornographic, or adult entertainment material.",
        "Yes: the page itself is dedicated sexually explicit, pornographic, or adult erotic content meant for sexual entertainment.",
        "No: the page is mainstream entertainment, celebrity or music news, awards coverage, pop culture, political satire, a biography, or other safe media.",
    ),
    block(
        "streaming",
        "streaming",
        "Block streaming pages: watching movies, television series, or full video episodes.",
        "Yes: the page itself is a dedicated video streaming service, film catalog, or full TV episode viewing platform.",
        "No: the page is music or audio streaming, a store, a news or tech article, a single video clip, a search results page, or information about a show.",
    ),
];
