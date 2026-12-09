//! When the browser guard is armed. Any enforced website rule arms it, and that includes the
//! nsfw and streaming packs, which are ordinary pack rules. With zero enabled rules the guard
//! is off and closes nothing.

use leko_core::models::Target;

/// True for the rule kinds that judge web pages in a browser: specific websites, allow-only
/// websites, topic detected websites (policy packs included) and custom website rules.
pub fn target_arms_guard(target: &Target) -> bool {
    matches!(
        target,
        Target::SpecificWebsites { .. }
            | Target::AllowOnlyWebsites { .. }
            | Target::TopicDetectedWebsites { .. }
            | Target::CustomWebsiteRule { .. }
    )
}

/// Armed when a website rule is enforced right now.
pub fn guard_armed(website_rule_enforced: bool) -> bool {
    website_rule_enforced
}

/// Armed for a set of rule targets that are enforced right now.
pub fn armed_for_targets(enforced: &[&Target]) -> bool {
    guard_armed(enforced.iter().any(|target| target_arms_guard(target)))
}
