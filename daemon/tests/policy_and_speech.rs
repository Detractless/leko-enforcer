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
