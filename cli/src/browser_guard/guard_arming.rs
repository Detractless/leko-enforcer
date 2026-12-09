//! When the browser guard is armed. Any enforced website rule arms it, and so does hard safety,
//! which is always on: the always on safety filters (adult content and streaming) have no switch,
//! so the guard stays armed even when the rules file is empty.

use leko_core::models::Target;

/// Hard safety has no off switch anywhere in Leko, so it always arms the guard.
pub const HARD_SAFETY_ALWAYS_ON: bool = true;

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

/// Armed when a website rule is enforced right now or hard safety is on.
pub fn guard_armed(website_rule_enforced: bool, hard_safety_on: bool) -> bool {
    website_rule_enforced || hard_safety_on
}

/// Armed for a set of rule targets that are enforced right now.
pub fn armed_for_targets(enforced: &[&Target]) -> bool {
    guard_armed(enforced.iter().any(|target| target_arms_guard(target)), HARD_SAFETY_ALWAYS_ON)
}
