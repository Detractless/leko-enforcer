//! AC-013: a site entry with a path blocks only its section, before GLiDE, across hosts and
//! SPA route changes; the route is in the cache key; an earned pass lifts the section.

use leko_core::models::Target;
use leko_core::services::{pass_state_path, record_pass, save_pass_state, PassStateFile};
use leko_daemon::policy::build_v2_policy_at;
use leko_daemon::site_routes::section_match::matches_section;
use serde_json::json;

use crate::mock_glide::{body_text, page, request, MockGlide, BLOCK_WEBSITE};
use crate::site_rule;

fn matching() {
    for (entry, url, want) in [
        ("youtube.com/shorts", "https://m.youtube.com/shorts/xyz", true),
        ("youtube.com/shorts", "https://www.youtube.com/watch?v=1", false),
        ("youtube.com/shorts", "https://www.youtube.com/", false),
        ("reddit.com/r/nba", "https://old.reddit.com/r/NBA/comments/123", true),
        ("reddit.com/r/nba", "https://www.reddit.com/r/nba/", true),
        ("reddit.com/r/nba", "https://www.reddit.com/r/rust", false),
        ("reddit.com/r/nba", "https://www.reddit.com/r/nbacirclejerk", false),
        ("x.com/explore", "https://twitter.com/explore", true),
        ("x.com/explore", "https://x.com/home", false),
        ("https://www.youtube.com/shorts/", "https://youtube.com/SHORTS/a?feature=share", true),
        ("https://www.news.example/a", "https://news.example/a", false),
        ("example.com/news", "https://www.example.com/News/today", true),
        ("example.com/news", "https://example.com/newsletter", false),
        ("youtube.com", "https://www.youtube.com/shorts/xyz", false),
    ] {
        assert_eq!(matches_section(entry, url), want, "{entry} vs {url}");
    }
}

pub async fn check() {
    matching();
    let mock = MockGlide::new();
    let path = mock.dir.path().join("rules.json");
    let entries = vec!["youtube.com/shorts".into(), "reddit.com/r/nba".into(), "x.com/explore".into(), "whole.example".into()];
    let sections = site_rule("sections", Target::SpecificWebsites { sites: entries });
    let nsfw = leko_core::domain::pack_rule("nsfw", "adult content", crate::AT);
    let rules = vec![sections.clone(), nsfw];
    leko_core::store::save(&path, &leko_core::store::NativeStore { version: 1, rules }).unwrap();

    let blocked: Vec<String> = build_v2_policy_at(&path, chrono::Utc::now()).blocked.into_iter().map(|b| b.domain).collect();
    assert_eq!(blocked, ["whole.example"], "/api/policy leaves section domains out");

    let service = mock.service(Some(&path));
    let html = "<html><head><title>Clip</title></head><body><p>A short video page about trick shots.</p></body></html>";
    let visit = |url: &str| request(json!({ "url": url, "title": "Clip", "html": html }));
    for url in ["https://m.youtube.com/shorts/xyz", "https://old.reddit.com/r/NBA/comments/123", "https://twitter.com/explore"] {
        let record = service.evaluate_page(visit(url)).await;
        assert_eq!((record.verdict.as_str(), record.policy_triggered.as_deref()), ("BLOCK", Some("sections rule")), "{url}");
        assert!(!record.cached, "{url}");
    }
    assert!(mock.calls().is_empty(), "a section block never calls GLiDE");
    for url in ["https://www.youtube.com/watch?v=1", "https://www.reddit.com/r/rust", "https://x.com/home"] {
        assert_eq!(service.evaluate_page(visit(url)).await.verdict, "ALLOW", "{url} is not in a section");
    }
    assert_eq!(mock.calls_in_mode("website").len(), 3, "other pages still go to GLiDE");
    // SPA route change: /watch then /shorts with the same title and html.
    assert_eq!(service.evaluate_page(visit("https://www.youtube.com/watch?v=2")).await.verdict, "ALLOW");
    assert_eq!(service.evaluate_page(visit("https://www.youtube.com/shorts/2")).await.verdict, "BLOCK");

    // An earned pass lifts the section.
    let mut state = PassStateFile::default();
    let moment = leko_core::clock::Moment { utc: chrono::Utc::now(), zone: chrono_tz::UTC };
    record_pass(&mut state, &sections, &moment, moment.utc.format("%Y-%m-%d").to_string()).unwrap();
    save_pass_state(&pass_state_path(&path), &state).unwrap();
    assert_eq!(service.evaluate_page(visit("https://m.youtube.com/shorts/xyz")).await.verdict, "ALLOW", "the pass lifts it");

    // The route is in the cache key: same title and text, a /watch ALLOW is not reused for /shorts.
    let plain = MockGlide::new();
    let only_nsfw = plain.service_with_nsfw();
    let text = body_text("clip", 20);
    let watch = page("https://www.youtube.com/watch?v=9", "Clip", &text);
    assert_eq!(only_nsfw.evaluate_page(watch).await.verdict, "ALLOW");
    let again = only_nsfw.evaluate_page(page("https://www.youtube.com/watch?v=9", "Clip", &text)).await;
    assert!(again.cached, "the same route reuses its verdict");
    plain.answer_website(BLOCK_WEBSITE);
    let shorts = only_nsfw.evaluate_page(page("https://www.youtube.com/shorts/9", "Clip", &text)).await;
    assert_eq!((shorts.verdict.as_str(), shorts.cached), ("BLOCK", false), "a /shorts page is judged on its own");
    assert_eq!(plain.calls_in_mode("website").len(), 2);
}
