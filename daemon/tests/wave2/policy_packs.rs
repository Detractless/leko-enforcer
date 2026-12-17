//! AC-008, AC-009 and AC-016 (policy-packs-and-voice-custom-rules): active packs ride the same
//! glide batch as custom rules, with the untouched Facts Blob, a fresh cache key whenever the
//! pack set changes, and edits picked up on the next evaluate with no restart.

use std::path::Path;

use leko_core::domain::pack_rule;
use leko_core::models::policy_pack;
use leko_core::store::{save, NativeStore};
use leko_core::TechnologyManagementRule;
use leko_daemon::custom_rules::{rules_hash, RuleToScore};
use leko_daemon::evaluate::DaemonService;
use serde_json::{json, Value};

use super::mock_glide::{body_text, page, request, MockGlide, ALLOW_RULES};

const AT: &str = "2026-01-01T00:00:00Z";
const SOCIAL_WINS: &str = r#"{"verdict":"BLOCK","blocked_index":null,"policy_triggered":"social_media","scores":{"social_media":0.91}}"#;

fn pack(id: &str) -> TechnologyManagementRule {
    pack_rule(id, policy_pack(id).unwrap().spoken, AT)
}

fn write_rules(path: &Path, rules: Vec<TechnologyManagementRule>) {
    save(path, &NativeStore { version: 1, rules }).unwrap();
}

fn packs_of(call: &Value) -> Vec<String> {
    call["packs"].as_array().map_or(Vec::new(), |ids| ids.iter().map(|id| id.as_str().unwrap().to_string()).collect())
}

/// A page whose html makes a long Facts Blob, far past the glide input cap.
fn rich_page() -> leko_daemon::evaluate::EvaluateRequest {
    let paragraphs: String = (0..60).map(|n| format!("<p>Friends shared post number {n} with comments and likes.</p>")).collect();
    let html = format!("<html><head><title>Feed</title><meta name=\"description\" content=\"A social feed\"></head><body><h1>Your feed</h1>{paragraphs}</body></html>");
    request(json!({ "url": "https://feed.example/home", "title": "Feed", "html": html, "text": "" }))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn packs_get_the_untouched_facts_blob_and_thin_pages_are_still_scored() {
    let mock = MockGlide::new();
    let path = mock.dir.path().join("rules.json");
    write_rules(&path, vec![pack("social_media"), pack("email"), pack("nsfw")]);
    let service = mock.service(Some(&path));

    service.evaluate_page(rich_page()).await;
    let website = mock.calls_in_mode("website");
    let batch = mock.calls_in_mode("custom_rules");
    assert_eq!((website.len(), batch.len()), (1, 1), "one website call, then one pack batch");
    let blob = website[0]["text"].as_str().unwrap();
    assert!(blob.chars().count() > 1000, "the rich page must make a long blob, got {}", blob.len());
    assert_eq!(batch[0]["text"].as_str().unwrap(), blob, "packs must get the website input byte for byte");
    assert_eq!(packs_of(&batch[0]), vec!["email".to_string(), "social_media".to_string()]);
    assert_eq!(batch[0]["rules"], json!([]), "packs alone still make the batch");

    mock.clear_calls();
    service.evaluate_page(page("https://thin.example/", "Thin", "Hi")).await;
    let website = mock.calls_in_mode("website");
    let batch = mock.calls_in_mode("custom_rules");
    assert_eq!(batch.len(), 1, "a thin page still gets its pack batch");
    assert_eq!(batch[0]["text"], website[0]["text"]);
    assert_eq!(batch[0]["text"], "[Thin | thin.example] This webpage is Thin");

    // A worker answer that cannot be read counts as a failure: the page is allowed for now but
    // the verdict is not cached, so the next visit scores the packs again.
    mock.answer_rules("not json at all");
    let flaky = || page("https://flaky.example/", "Flaky", &body_text("flaky", 30));
    assert_eq!(service.evaluate_page(flaky()).await.verdict, "ALLOW");
    mock.answer_rules(SOCIAL_WINS);
    mock.clear_calls();
    let record = service.evaluate_page(flaky()).await;
    assert_eq!(mock.calls_in_mode("custom_rules").len(), 1, "a failed batch must not be cached");
    assert_eq!((record.verdict.as_str(), record.policy_triggered.as_deref()), ("BLOCK", Some("social_media")));

    // A website block is final: packs are never even asked, so no allow pack can undo it.
    mock.answer_website(super::mock_glide::BLOCK_WEBSITE);
    mock.clear_calls();
    let record = service.evaluate_page(page("https://adult.example/", "X", &body_text("adult", 30))).await;
    assert_eq!((record.verdict.as_str(), record.policy_triggered.as_deref()), ("BLOCK", Some("nsfw")));
    assert!(mock.calls_in_mode("custom_rules").is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn toggling_a_pack_invalidates_cached_verdicts_at_once() {
    let cfg = MockGlide::new().config();
    let rules = [RuleToScore::plain("Block recipe pages.", None)];
    let hash = |packs: &[&str]| {
        let ids: Vec<String> = packs.iter().map(|id| id.to_string()).collect();
        rules_hash(&cfg, &[], None, &rules, &ids)
    };
    assert_eq!(hash(&["games", "music"]), hash(&["music", "games"]), "pack order must not matter");
    assert_ne!(hash(&[]), hash(&["games"]), "turning a pack on must change the key");
    assert_ne!(hash(&["games"]), hash(&["games", "email"]), "an allow pack must change the key too");

    let mock = MockGlide::new();
    let path = mock.dir.path().join("rules.json");
    write_rules(&path, vec![]);
    let service = mock.service(Some(&path));
    let feed = || page("https://social.example/feed", "Feed", &body_text("feed", 40));

    assert_eq!(service.evaluate_page(feed()).await.verdict, "ALLOW");
    assert!(service.evaluate_page(feed()).await.cached, "same page, same packs: the cache serves it");

    mock.answer_rules(SOCIAL_WINS);
    write_rules(&path, vec![pack("social_media")]);
    mock.clear_calls();
    let record = service.evaluate_page(feed()).await;
    assert!(!record.cached, "a pack turned on must skip the old cached ALLOW");
    assert_eq!((record.verdict.as_str(), record.policy_triggered.as_deref()), ("BLOCK", Some("social_media")));
    assert_eq!(packs_of(&mock.calls_in_mode("custom_rules")[0]), vec!["social_media".to_string()]);

    let mut off = pack("social_media");
    off.enabled = false;
    write_rules(&path, vec![off]);
    mock.answer_rules(ALLOW_RULES);
    mock.clear_calls();
    let record = service.evaluate_page(feed()).await;
    assert_eq!(record.verdict, "ALLOW", "a pack turned off must never serve the cached BLOCK");
    assert!(record.cached, "with no packs again, the first no-pack ALLOW is the matching verdict");
    assert!(mock.calls_in_mode("custom_rules").is_empty(), "no packs and no rules means no batch");
}

/// Evaluates a fresh page and returns its custom_rules batch call, if any.
async fn batch_after(service: &DaemonService, mock: &MockGlide, step: &str) -> Option<Value> {
    mock.clear_calls();
    let url = format!("https://voice.example/{step}");
    service.evaluate_page(page(&url, "Voice", &body_text(step, 30))).await;
    mock.calls_in_mode("custom_rules").pop()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn voice_rule_and_pack_edits_reach_the_next_evaluate_without_restart() {
    use leko_core::Clock;
    use leko_voice::custom_rules::handle;
    use leko_voice::dialog::spec;

    let mock = MockGlide::new();
    let path = mock.dir.path().join("rules.json");
    let service = mock.service(Some(&path));
    let now = leko_core::io::SystemClock::new("UTC".parse().unwrap()).moment();
    let say = |text: &str| handle(text, &path, &now).unwrap_or_else(|| panic!("voice ignored {text:?}"));
    assert_eq!(say("Block websites about sports streaming"), "Saved a rule blocking sites about sports streaming.");
    let batch = batch_after(&service, &mock, "added").await.expect("the voice rule must be scored at once");
    let rule = batch["rules"][0]["rule"].as_str().unwrap();
    assert!(rule.contains("sports streaming"), "{rule}");
    assert!(packs_of(&batch).is_empty());

    assert_eq!(say("Block social media"), "The social media pack is now on.");
    let batch = batch_after(&service, &mock, "packed").await.unwrap();
    assert_eq!(packs_of(&batch), vec!["social_media".to_string()], "the voice pack must be scored at once");

    assert_eq!(say("Turn off the social media pack"), "The social media pack is now off.");
    let batch = batch_after(&service, &mock, "unpacked").await.unwrap();
    assert!(packs_of(&batch).is_empty(), "a pack turned off by voice must drop out at once");
    assert_eq!(service.rules_file.warnings(), 0, "every file voice wrote must load cleanly");

    for broken in ["{ not json", ""] {
        std::fs::write(&path, broken).unwrap();
        assert_eq!(say("Block gaming sites"), spec::say("errors.unreadable", &[]));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), broken, "voice must never overwrite a bad rules file");
    }
}
