//! The website_speed test target: the custom rules mode (AC-009, AC-010) and the policy packs
//! (AC-004 to AC-007, AC-018). mod.rs is the shared harness, also used by pass_k_parity.rs.
//! Run: cargo test --release --offline -p leko-glide --test website_speed -- --test-threads=1
#![allow(dead_code)]

#[path = "mod.rs"]
mod harness;

use harness::{page_engines, regression_pages};

mod custom_rules;
mod nsfw_streaming_packs;
mod policy_packs;
