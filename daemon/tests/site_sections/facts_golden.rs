//! AC-014: the Facts Blob line and the GLiDE input match golden strings recorded from `main`
//! before this feature, both directly and as the GLiDE worker receives them.

use leko_daemon::evaluate::{glide_input_for, page_facts_for};
use leko_daemon::page_facts::page_facts_line;
use serde_json::{json, Value};

use crate::mock_glide::{request, MockGlide};

pub async fn check() {
    let raw = include_str!("../data/site_sections_golden.json");
    let golden: Value = serde_json::from_str(raw).unwrap();
    let cases = golden["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 4, "watch, shorts, reddit thread and plain article");
    let mock = MockGlide::new();
    let service = mock.service_with_nsfw();
    for case in cases {
        let text = |field: &str| case[field].as_str().unwrap().to_string();
        let (name, url, title, html) = (text("name"), text("url"), text("title"), text("html"));
        let facts = page_facts_line(&url, &html);
        assert_eq!(facts, text("facts_line"), "{name}: facts line");
        assert_eq!(page_facts_for(&url, &html, ""), facts, "{name}: facts for");
        let host = url::Url::parse(&url).unwrap().host_str().unwrap().to_string();
        let input = glide_input_for(&title, &host, &facts, facts.split_whitespace().count());
        assert_eq!(input, text("glide_input"), "{name}: glide input");

        mock.clear_calls();
        service.evaluate_page(request(json!({ "url": url, "title": title, "html": html, "force_evaluate": true }))).await;
        let calls = mock.calls_in_mode("website");
        assert_eq!(calls.len(), 1, "{name}");
        assert_eq!(calls[0]["text"].as_str().unwrap(), text("glide_input"), "{name}: the worker gets the same bytes");
    }
}
