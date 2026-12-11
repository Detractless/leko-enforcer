pub mod lifecycle;
pub mod model_store;
pub mod msi;
pub mod pass_k;
pub mod prompt;
pub mod scoring;
pub mod tokenizer;
pub mod types;
pub mod v3_asset;
pub mod website_speed;
pub mod website_verdict;

pub use lifecycle::GlideEngine;
pub use model_store::{
    process_phys_footprint_bytes, resolve_model_dir, sha256_file, validate_model_dir,
    validate_model_dir_for, warm_model_file,
};
pub use pass_k::{route_turn, route_turn_in_frame, route_turn_with_state, TurnRouteOutcome};
pub use prompt::Prompter;
pub use scoring::{build_choice_result, build_noul_result, softmax_slice, BatchAnswer, BatchQuestion, Scorer};
pub use tokenizer::GlideTokenizer;
pub use v3_asset::{choose_model_file, model_file_to_open, q8_allowed_for, q8_file_version, ModelFileChoice};
pub use types::{
    ChoiceRequest, ChoiceResult, DecisionConfig, DecisionError, ExecutionProvider, GlideConfig,
    ModelManifest, ModelVariant, NoulRequest, NoulResult,
};
pub use website_speed::cli_request::{ChoiceItem, CliRequest};
pub use website_speed::custom_rules::{
    custom_rules_request, evaluate_custom_rules, score_custom_rules, CustomRuleSpec, CustomRulesVerdict,
};
pub use website_speed::policy_packs::{
    compose_pack_verdict, evaluate_packs_and_rules, find_pack, pack_request, policy_packs, resolve_packs,
    score_packs_and_rules, with_website_check, PackEffect, PackRulesVerdict, PackWording, POLICY_PACK_THRESHOLD,
};
pub use website_speed::safety_trees::{evaluate_website_for, evaluate_website_for_with, SafetyTrees};
pub use website_speed::{choose_website_mode, website_mode, WebsiteMode, DEFAULT_WEBSITE_MODE, WEBSITE_MODE_ENV};
pub use website_verdict::{
    custom_rule_request, enforce_policy_invariants, evaluate_custom_rule_choice, evaluate_policy_pack, evaluate_website,
    evaluate_website_with,
    PolicyPackSpec, WebsiteVerdict, DEFAULT_CUSTOM_RULE_THRESHOLD,
};
