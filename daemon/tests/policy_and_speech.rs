use leko_daemon::policy::{build_v2_policy, format_block_speech, HandoffDebouncer};
use serde_json::json;

#[test]
fn in_process_policy_and_spoken_block_copy_match_contract() {
    let tmp = tempfile::tempdir().unwrap();
    let pol = build_v2_policy(&tmp.path().join("missing-settings.zip"));
    assert!(pol.blocked.is_empty());

    assert_eq!(
        format_block_speech("https://example.com", "nsfw", None, None),
        "This site is blocked by a safety filter."
    );
    assert_eq!(
        format_block_speech("https://example.com", "hard_safety:nsfw", None, None),
        "This site is blocked by a safety filter."
    );
    assert_eq!(
        format_block_speech("reddit.com", "social_media", None, Some("available")),
        "reddit.com is blocked because it's in the social media category. A Pass is available for this rule."
    );

    let meta = json!({"mechanic":"time_limit","rule_title":"Focus","end_text":"5 PM"});
    assert_eq!(
        format_block_speech("youtube.com", "blocked", Some(&meta), Some("used_all")),
        "youtube.com is blocked until 5 PM because you've reached your rule called Focus. You've used all the Passes for this rule."
    );

    let debouncer = HandoffDebouncer::default();
    let handoff_path = tmp.path().join("block-handoff.json");
    let first = debouncer
        .emit(&handoff_path, "reddit.com", "social_media", "reddit.com is blocked.")
        .expect("first emit");
    assert_eq!(first["version"], 1);
    assert!(handoff_path.is_file());
    assert!(debouncer
        .emit(&handoff_path, "reddit.com", "social_media", "reddit.com is blocked.")
        .is_none());
}

/// A one-line glide stand-in that prints the contents of `answer.json` for every request. It
/// is a shell script made runnable with chmod, so callers use it on unix only.
fn fixed_glide(dir: &std::path::Path) -> std::sync::Arc<leko_daemon::workers::WorkerPool> {
    let bin = dir.join("glide.sh");
    let script = format!("#!/bin/sh\nwhile IFS= read -r line; do cat '{}/answer.json'; done\n", dir.display());
    std::fs::write(&bin, script).unwrap();
    assert!(std::process::Command::new("chmod").arg("755").arg(&bin).status().unwrap().success());
    leko_daemon::workers::WorkerPool::new(leko_daemon::workers::WorkerConfig {
        glide_bin: bin,
        glide_ep: "cpu".to_string(),
        glide_model_dir: None,
        glide_warm_file: None,
        idle_timeout: std::time::Duration::from_secs(30),
    })
}

#[test]
fn pack_blocks_speak_the_plain_category_name() {
    use leko_daemon::custom_rules::{score_rules, RuleToScore, RulesOutcome};
    let named = [
        ("games", "gaming"),
        ("gambling", "gambling"),
        ("music", "music"),
        ("shopping", "shopping"),
        ("food_delivery", "food delivery"),
        ("coding", "coding"),
        ("social_media", "social media"),
        ("ai_chatbots", "AI chatbot"),
        ("manga_comics", "manga and comics"),
    ];
    for (id, name) in named {
        let spoken = format_block_speech("https://www.example.com/page", id, None, None);
        assert_eq!(spoken, format!("example.com is blocked because it's in the {name} category."));
        assert!(!spoken.contains('_'), "{spoken}");
    }

    // Glide names the highest scoring winner; the daemon must speak exactly that one.
    if !cfg!(unix) {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let workers = fixed_glide(tmp.path());
    let rules = vec![RuleToScore::plain("Block recipe pages.", None)];
    let packs = vec!["coding".to_string(), "games".to_string()];
    let answer = |line: &str| std::fs::write(tmp.path().join("answer.json"), format!("{line}\n")).unwrap();
    let speak = |outcome: RulesOutcome| match outcome {
        RulesOutcome::Block(reason) => format_block_speech("code.example", &reason, None, None),
        other => panic!("expected a block, got {other:?}"),
    };

    answer(r#"{"verdict":"BLOCK","blocked_index":null,"policy_triggered":"coding","scores":{"coding":0.93,"games":0.71}}"#);
    let pack_wins = score_rules(&workers, "page", &rules, &packs);
    assert_eq!(speak(pack_wins), "code.example is blocked because it's in the coding category.");

    answer(r#"{"verdict":"BLOCK","blocked_index":0,"policy_triggered":null,"scores":{"coding":0.75}}"#);
    let rule_wins = score_rules(&workers, "page", &rules, &packs);
    assert_eq!(rule_wins, RulesOutcome::Block("custom_rule:Block recipe pages.".to_string()));

    answer(r#"{"verdict":"BLOCK","blocked_index":null,"policy_triggered":"music"}"#);
    assert_eq!(score_rules(&workers, "page", &rules, &packs), RulesOutcome::Failed, "a pack that was not sent cannot win");
    answer(r#"{"verdict":"BLOCK","blocked_index":null,"policy_triggered":"email"}"#);
    let allow_pack = vec!["email".to_string()];
    assert_eq!(score_rules(&workers, "page", &[], &allow_pack), RulesOutcome::Failed, "an allow pack never blocks");
}
