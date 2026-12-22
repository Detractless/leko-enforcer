//! Commands that pick saved rules without naming a site: "turn them both off", "the first two",
//! "everything except Reddit", "the ones that are off". Each is answered from the real rules file
//! and what the chat showed last, before any router call.

mod delete_and_seal;
mod in_view;
mod polite_route;
mod switch_many;
mod which_rules;

use leko_core::models::Seal;

use crate::{site_rule, Thread};

/// Four rules, all on, in this saved order: YouTube, Reddit, TikTok, Instagram.
pub fn four() -> Thread {
    Thread::with(vec![
        site_rule("yt", "Block YouTube", &["youtube.com"], Seal::NoSeal),
        site_rule("rd", "Block Reddit", &["reddit.com"], Seal::NoSeal),
        site_rule("tt", "TikTok time", &["tiktok.com"], Seal::NoSeal),
        site_rule("ig", "Instagram", &["instagram.com"], Seal::NoSeal),
    ])
}

/// Two rules, both on: YouTube with `seal` and Reddit with no seal.
pub fn two(seal: Seal) -> Thread {
    Thread::with(vec![crate::youtube(seal), site_rule("rd", "Block Reddit", &["reddit.com"], Seal::NoSeal)])
}

/// Which saved rules are on, in saved order.
pub fn on(thread: &Thread) -> Vec<bool> {
    thread.saved().iter().map(|rule| rule.enabled).collect()
}
