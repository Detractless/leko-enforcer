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

/// A glide stand-in that logs every request line and answers BLOCK for the streaming tree.
fn logging_glide(dir: &std::path::Path) -> std::sync::Arc<leko_daemon::workers::WorkerPool> {
    let bin = dir.join("logging-glide.sh");
    let answer = r#"{"verdict":"BLOCK","policy_triggered":"streaming","blocked_index":null}"#;
    let script = format!(
        "#!/bin/sh\nwhile IFS= read -r line; do printf '%s\\n' \"$line\" >> '{d}/calls.jsonl'; echo '{answer}'; done\n",
        d = dir.display()
    );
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

fn movie_page() -> leko_daemon::evaluate::EvaluateRequest {
    let body = "Watch full movies and TV episodes online. ".repeat(12);
    serde_json::from_value(json!({ "url": "https://movies.example/watch", "title": "Watch movies", "text": body })).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn zero_enabled_rules_allow_every_page_without_running_glide() {
    use leko_core::domain::pack_rule;
    use leko_core::store::{save, NativeStore};
    if !cfg!(unix) {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let calls = || std::fs::read_to_string(tmp.path().join("calls.jsonl")).unwrap_or_default();
    let rules_path = tmp.path().join("rules.json");
    let service = |rules: Option<&std::path::Path>| {
        leko_daemon::evaluate::DaemonService::new(logging_glide(tmp.path()), tmp.path().join("runtime"), rules.map(Into::into))
    };

    // No rules file at all, then an empty one: every page is allowed and glide is never called.
    save(&rules_path, &NativeStore { version: 1, rules: vec![] }).unwrap();
    for path in [None, Some(rules_path.as_path())] {
        let record = service(path).evaluate_page(movie_page()).await;
        assert_eq!((record.verdict.as_str(), record.policy_triggered), ("ALLOW", None));
    }
    assert!(calls().is_empty(), "no glide call may run with zero enabled rules: {}", calls());

    // A disabled nsfw pack is zero enabled rules too.
    let mut off = pack_rule("nsfw", "adult content", "2026-01-01T00:00:00Z");
    off.enabled = false;
    save(&rules_path, &NativeStore { version: 1, rules: vec![off] }).unwrap();
    assert_eq!(service(Some(&rules_path)).evaluate_page(movie_page()).await.verdict, "ALLOW");
    assert!(calls().is_empty(), "a pack that is off runs nothing");

    // Turning the streaming pack on runs only the streaming tree, and its block counts.
    let on = pack_rule("streaming", "streaming", "2026-01-01T00:00:00Z");
    save(&rules_path, &NativeStore { version: 1, rules: vec![on] }).unwrap();
    let record = service(Some(&rules_path)).evaluate_page(movie_page()).await;
    assert_eq!((record.verdict.as_str(), record.policy_triggered.as_deref()), ("BLOCK", Some("streaming")));
    let sent: Vec<serde_json::Value> = calls().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(sent.len(), 1, "one website call");
    assert_eq!((sent[0]["mode"].as_str(), &sent[0]["trees"]), (Some("website"), &json!(["streaming"])));
}

#[test]
fn policy_lists_blocked_and_allow_only_sites_from_real_rule_shapes() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("rules.json");
    let sample = leko_core::domain::pack_rule("games", "gaming", "2026-01-01T00:00:00Z");
    let shape = serde_json::to_value(&sample).unwrap();
    let write = |rules: Vec<serde_json::Value>| std::fs::write(&path, json!({"version": 1, "rules": rules}).to_string()).unwrap();
    let make = |id: &str, name: &str, enabled: bool, target: serde_json::Value| {
        let mut row = shape.clone();
        row["id"] = json!(id);
        row["name"] = json!(name);
        row["enabled"] = json!(enabled);
        row["target"] = target;
        row
    };
    write(vec![
        make("r1", "No news", true, json!({"kind": "specific_websites", "sites": ["https://www.news.example/a", "forum.example"]})),
        make("r2", "Off rule", false, json!({"kind": "specific_websites", "sites": ["off.example"]})),
        make("r3", "Topics", true, json!({"kind": "topic_detected_websites", "topics": [], "policy_packs": ["games"]})),
    ]);
    let pol = build_v2_policy(&path);
    let domains: Vec<&str> = pol.blocked.iter().map(|b| b.domain.as_str()).collect();
    assert_eq!(domains, ["news.example", "forum.example"]);
    assert_eq!(pol.blocked[0].rule_id, "r1");
    let wire = serde_json::to_value(&pol).unwrap();
    assert!(wire["blocked"].is_array(), "the extension loops over blocked, so it must be an array");
    assert_eq!(wire["blocked"][0], json!({"domain": "news.example", "rule_id": "r1", "rule_title": "No news", "mechanic": "schedule"}));
    assert!(pol.allow_only.is_none() && pol.allowed.is_empty());
    assert_eq!(pol.blocked_meta("https://news.example/x").unwrap()["rule_title"], "No news");

    // An allow-only rule turns allow-only on with its sites; a rule kind this build does not know
    // is skipped and the other rules still load.
    write(vec![
        make("a1", "Only these", true, json!({"kind": "allow_only_websites", "allowed_sites": ["docs.example"], "allowed_topics": []})),
        make("x1", "Future", true, json!({"kind": "teleport_websites", "where": "mars"})),
        make("r1", "No news", true, json!({"kind": "specific_websites", "sites": ["news.example"]})),
    ]);
    let pol = build_v2_policy(&path);
    assert_eq!(pol.allow_only.as_ref().unwrap()["rule_id"], "a1");
    assert_eq!(pol.allowed, ["docs.example"]);
    assert_eq!(pol.blocked.len(), 1, "the unknown rule is skipped, not fatal");

    std::fs::write(&path, "not json").unwrap();
    assert!(build_v2_policy(&path).blocked.is_empty(), "a broken file means no rules, not a crash");
}
