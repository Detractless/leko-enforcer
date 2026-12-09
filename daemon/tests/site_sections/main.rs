#![cfg(unix)]
//! Contract pomodoro-restart-seal-and-adapters, daemon side: Pomodoro phases in policy and the
//! cache key, pure Rust site routes, section entries, and a byte-identical Facts Blob.

#[path = "../wave2/mock_glide.rs"]
#[allow(dead_code)]
mod mock_glide;

mod facts_golden;
mod pomodoro_policy;
mod routes;
mod sections;

use chrono::{DateTime, Utc};
use leko_core::models::{Pass, PassCap, PassLength, PassRequirement, Target};
use leko_core::TechnologyManagementRule;

pub const AT: &str = "2026-01-01T00:00:00Z";

/// A website rule with a 30 minute countdown pass, always on unless the test sets a schedule.
pub fn site_rule(id: &str, target: Target) -> TechnologyManagementRule {
    let base = leko_core::domain::pack_rule("games", "gaming", AT);
    let pass = Pass::EarnPass {
        requirement: PassRequirement::CountdownPass { wait_seconds: 60 },
        length: PassLength::TimedPass { minutes: 30 },
        cap: PassCap::UnlimitedPasses,
    };
    TechnologyManagementRule { id: id.into(), name: format!("{id} rule"), target, pass, ..base }
}

pub fn at(text: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(text).unwrap().with_timezone(&Utc)
}

#[test]
fn policy_and_cache_key_follow_pomodoro_work_and_break() {
    pomodoro_policy::check();
}

#[test]
fn site_routes_classify_youtube_reddit_and_x_urls() {
    routes::check();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_section_entry_blocks_only_its_section_across_spa_route_changes() {
    sections::check().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn facts_blob_and_glide_input_stay_byte_identical() {
    facts_golden::check().await;
}
