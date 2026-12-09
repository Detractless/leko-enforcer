//! AC-013 to AC-016: lookup speed on a full cache, the hit rules, the bounds, and in-flight dedupe.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use leko_core::models::{Pass, Penalty, Schedule, Seal, Target};
use leko_core::store::{save, NativeStore};
use leko_core::TechnologyManagementRule;
use leko_daemon::custom_rules::{rules_hash, RuleToScore};
use leko_daemon::evaluate::{DaemonService, EvaluationRecord};
use leko_daemon::live_cache::in_flight::{wait_for, Flight, InFlight, Waited};
use leko_daemon::live_cache::page_tokens::{jaccard, Sketch, BODY_SKETCH};
use leko_daemon::live_cache::{HitKind, PageKey, VerdictCache, CACHE_DOMAINS, CACHE_TTL, SLOTS_PER_DOMAIN};
use serde_json::json;

use super::mock_glide::{body_text, page, request, words, MockGlide, BLOCK_WEBSITE};
use crate::net_bytes_on_this_thread;

fn letters(mut n: usize) -> String {
    let mut out = String::new();
    loop {
        out.push((b'a' + (n % 26) as u8) as char);
        n /= 26;
        if n == 0 {
            break out;
        }
    }
}

const TITLE: &str = "Shared page title for every slot";

/// A full cache: 512 domains by 8 slots, each page with more distinct words than a sketch keeps.
fn full_cache(rules: u64, domains: usize) -> VerdictCache {
    let mut cache = VerdictCache::new();
    for d in 0..domains {
        let domain = format!("site{d}.test");
        for s in 0..SLOTS_PER_DOMAIN {
            let body = words(&format!("{}q", letters(d * SLOTS_PER_DOMAIN + s)), 320).join(" ");
            let verdict = if s % 2 == 0 { "ALLOW" } else { "BLOCK" };
            assert!(cache.insert(&PageKey::new(&domain, TITLE, &body, rules), verdict, Some("nsfw".to_string())));
        }
    }
    cache
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

#[test]
fn full_cache_lookup_median_under_50_microseconds() {
    let mut cache = full_cache(7, CACHE_DOMAINS);
    assert_eq!((cache.domain_count(), cache.slot_count()), (CACHE_DOMAINS, CACHE_DOMAINS * SLOTS_PER_DOMAIN));
    let bodies: Vec<String> = (0..2001).map(|n| words(&format!("{}z", letters(n)), 320).join(" ")).collect();
    let (mut build, mut lookup) = (Vec::new(), Vec::new());
    for (n, body) in bodies.iter().enumerate() {
        let domain = format!("site{}.test", (n * 37) % CACHE_DOMAINS);
        let started = Instant::now();
        let key = PageKey::new(&domain, TITLE, body, 7);
        build.push(started.elapsed());
        let started = Instant::now();
        let hit = cache.lookup(&key);
        lookup.push(started.elapsed());
        assert!(hit.is_none(), "a page with new words must miss after checking every slot");
    }
    let (build, lookup) = (median(build), median(lookup));
    println!("full cache lookup median {:.2} us; page key build median {:.2} us", lookup.as_secs_f64() * 1e6, build.as_secs_f64() * 1e6);
    if cfg!(debug_assertions) {
        return;
    }
    assert!(lookup < Duration::from_micros(50), "lookup median {lookup:?} is not under 50 us");
}

fn joined(parts: &[Vec<String>]) -> String {
    parts.concat().join(" ")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cache_hits_need_same_rules_hash_and_both_jaccard_bars() {
    let mut cache = VerdictCache::new();
    let (s78, s77) = (words("shared", 78), words("shared", 77));
    let (a11, a12, b11) = (words("aonly", 11), words("aonly", 12), words("bonly", 11));
    let body_a = joined(&[s78.clone(), a11.clone()]);
    let at = |domain: &str, title: &str, body: &str, rules: u64| PageKey::new(domain, title, body, rules);
    assert!(cache.insert(&at("a.test", TITLE, &body_a, 1), "BLOCK", Some("nsfw".to_string())));
    let near = cache.lookup(&at("a.test", TITLE, &joined(&[s78.clone(), b11.clone()]), 1));
    assert_eq!(near.map(|(v, k)| (v.verdict(), k)), Some(("BLOCK", HitKind::Near)), "body Jaccard 0.78 must hit");
    assert!(cache.lookup(&at("a.test", TITLE, &body_a, 2)).is_none(), "another rules_hash must miss");
    assert!(cache.lookup(&at("b.test", TITLE, &body_a, 1)).is_none(), "another domain must miss");
    assert!(cache.lookup(&at("a.test", TITLE, &words("other", 89).join(" "), 1)).is_none(), "a title-only match must miss");

    cache.insert(&at("c.test", TITLE, &joined(&[s77.clone(), a12]), 1), "ALLOW", None);
    assert!(cache.lookup(&at("c.test", TITLE, &joined(&[s77, b11.clone()]), 1)).is_none(), "body Jaccard 0.77 must miss");

    cache.insert(&at("d.test", "alpha bravo charlie", &body_a, 1), "ALLOW", None);
    let body_b = joined(&[s78, b11]);
    assert!(cache.lookup(&at("d.test", "alpha bravo charlie delta", &body_b, 1)).is_some(), "title Jaccard 0.75 must hit");
    assert!(cache.lookup(&at("d.test", "alpha bravo delta echo", &body_b, 1)).is_none(), "title Jaccard 0.4 must miss");
    let exact = cache.lookup(&at("d.test", "alpha bravo delta echo", &body_a, 1));
    assert_eq!(exact.map(|(_, k)| k), Some(HitKind::Exact));

    let stamped = |time: &str| format!("{body_a} updated {time} on 2026-12-0{} price $4{}", time.len() % 9, time.len());
    cache.insert(&at("e.test", TITLE, &stamped("12:30"), 1), "ALLOW", None);
    let moved = cache.lookup(&at("e.test", TITLE, &stamped("12:45:10"), 1));
    assert_eq!(moved.map(|(_, k)| k), Some(HitKind::Near), "numbers and timestamps must not block a near hit");

    let empty = Sketch::of("", BODY_SKETCH);
    assert_eq!(jaccard(&empty, &empty, BODY_SKETCH), 0.0, "two empty token sets must give 0.0, never 1.0");
    assert_eq!(jaccard(&Sketch::of("12 34:56 $7", BODY_SKETCH), &Sketch::of("98 76", BODY_SKETCH), BODY_SKETCH), 0.0);
    cache.insert(&at("f.test", "Loading", "12:30 2026 45", 1), "BLOCK", Some("nsfw".to_string()));
    assert!(cache.lookup(&at("f.test", "Loading", "12:31 2027 46", 1)).is_none(), "numeric-only pages hit by exact hash only");
    assert!(cache.lookup(&at("f.test", "Loading", "", 1)).is_none());
    assert_eq!(cache.lookup(&at("f.test", "Loading", "12:30 2026 45", 1)).map(|(_, k)| k), Some(HitKind::Exact));

    rules_hash_covers_every_input();
    rules_file_edit_misses_the_cache().await;
}

fn rules_hash_covers_every_input() {
    let mock = MockGlide::new();
    let cfg = mock.config();
    let rule = RuleToScore { text: "Rule".into(), yes_description: Some("yes".into()), no_description: Some("no".into()), threshold: None };
    let caller = vec!["Caller rule".to_string()];
    let base = rules_hash(&cfg, &caller, Some(0.5), &[rule.clone()], &[]);
    assert_eq!(base, rules_hash(&cfg, &caller, Some(0.5), &[rule.clone()], &[]));
    let mut seen = vec![base];
    let mut differs = |hash: u64, what: &str| {
        assert!(!seen.contains(&hash), "rules_hash ignores {what}");
        seen.push(hash);
    };
    differs(rules_hash(&cfg, &["Other".to_string()], Some(0.5), &[rule.clone()], &[]), "the caller rules");
    differs(rules_hash(&cfg, &caller, Some(0.6), &[rule.clone()], &[]), "the caller threshold");
    differs(rules_hash(&cfg, &caller, None, &[rule.clone()], &[]), "a missing caller threshold");
    let edits: [(&str, fn(&mut RuleToScore)); 4] = [
        ("rule text", |r| r.text.push('!')),
        ("yes_description", |r| r.yes_description = Some("yes!".into())),
        ("no_description", |r| r.no_description = None),
        ("rule threshold", |r| r.threshold = Some(0.7)),
    ];
    for (what, edit) in edits {
        let mut changed = rule.clone();
        edit(&mut changed);
        differs(rules_hash(&cfg, &caller, Some(0.5), &[changed], &[]), what);
    }
    let mut ep = cfg.clone();
    ep.glide_ep = "metal".into();
    differs(rules_hash(&ep, &caller, Some(0.5), &[rule.clone()], &[]), "the execution provider");
    let mut models = cfg.clone();
    models.glide_model_dir = Some(PathBuf::from("/models/other"));
    differs(rules_hash(&models, &caller, Some(0.5), &[rule.clone()], &[]), "the model folder");
    let worker = fs::File::options().write(true).open(&cfg.glide_bin).unwrap();
    worker.set_modified(std::time::SystemTime::now() + Duration::from_secs(60)).unwrap();
    differs(rules_hash(&cfg, &caller, Some(0.5), &[rule], &[]), "a rebuilt glide worker");
}

async fn rules_file_edit_misses_the_cache() {
    let mock = MockGlide::new();
    let path = mock.dir.path().join("rules.json");
    let store = |no: &str| {
        let text = "Block shopping pages.".to_string();
        let rule = TechnologyManagementRule {
            id: "c1".into(),
            name: "C".into(),
            enabled: true,
            target: Target::CustomWebsiteRule { text, yes_description: None, no_description: Some(no.into()) },
            schedule: Schedule::default(),
            penalty: Some(Penalty::ForceClosePenalty),
            pass: Pass::default(),
            seal: Seal::default(),
            created_at: "2026-01-01T00:00:00Z".into(),
            updated_at: "2026-01-01T00:00:00Z".into(),
        };
        save(&path, &NativeStore { version: 1, rules: vec![rule] }).unwrap();
    };
    store("No, it sells nothing");
    let service = mock.service(Some(&path));
    let shop = || page("https://shop.test/cart", "Cart", &body_text("cart", 30));
    assert!(!service.evaluate_page(shop()).await.cached);
    assert!(service.evaluate_page(shop()).await.cached);
    store("No, it is not a shop at all");
    assert!(!service.evaluate_page(shop()).await.cached, "a rules edit must not serve the old verdict");
    assert_eq!(mock.calls_in_mode("custom_rules").len(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cache_is_bounded_lru_with_ttl_and_skips_pending_and_forced() {
    let before = net_bytes_on_this_thread();
    let cache = full_cache(3, CACHE_DOMAINS + 88);
    let held = net_bytes_on_this_thread() - before;
    println!("full cache holds {:.2} MB of heap", held as f64 / 1e6);
    assert_eq!((cache.domain_count(), cache.slot_count()), (CACHE_DOMAINS, CACHE_DOMAINS * SLOTS_PER_DOMAIN));
    assert!(held <= 8_000_000, "a full cache holds {held} bytes, over 8 MB");

    let page_key = |domain: usize, slot: usize| PageKey::new(&format!("lru{domain}.test"), TITLE, &body_text(&letters(slot + 1000), 20), 3);
    let mut lru = VerdictCache::new();
    for d in 0..CACHE_DOMAINS {
        lru.insert(&page_key(d, 0), "ALLOW", None);
    }
    assert!(lru.lookup(&page_key(0, 0)).is_some());
    lru.insert(&page_key(CACHE_DOMAINS, 0), "ALLOW", None);
    assert_eq!(lru.domain_count(), CACHE_DOMAINS);
    assert!(lru.lookup(&page_key(1, 0)).is_none(), "the least recently used domain must go");
    assert!(lru.lookup(&page_key(0, 0)).is_some(), "a recently used domain must stay");
    for s in 1..SLOTS_PER_DOMAIN {
        lru.insert(&page_key(0, s), "BLOCK", Some("nsfw".to_string()));
    }
    assert!(lru.lookup(&page_key(0, 0)).is_some());
    lru.insert(&page_key(0, SLOTS_PER_DOMAIN), "ALLOW", None);
    assert!(lru.lookup(&page_key(0, 1)).is_none(), "the least recently used slot must go");
    assert!(lru.lookup(&page_key(0, 0)).is_some() && lru.lookup(&page_key(0, SLOTS_PER_DOMAIN)).is_some());

    let t0 = Instant::now();
    let mut ttl = VerdictCache::new();
    ttl.insert_at(&page_key(9, 9), "BLOCK", Some("nsfw".to_string()), t0);
    assert!(ttl.lookup_at(&page_key(9, 9), t0 + CACHE_TTL - Duration::from_secs(1)).is_some());
    assert!(ttl.lookup_at(&page_key(9, 9), t0 + CACHE_TTL).is_none(), "an entry must expire after 1 h");
    assert_eq!(ttl.domain_count(), 0);
    for verdict in ["PENDING", "ERROR", "", "allow"] {
        assert!(!ttl.insert(&page_key(9, 9), verdict, None), "{verdict:?} must not be stored");
        assert!(ttl.lookup(&page_key(9, 9)).is_none());
    }
    drop(cache);

    let mock = MockGlide::new();
    let service = mock.service_with_nsfw();
    let body = body_text("forced", 30);
    let forced = |force: bool| request(json!({ "url": "https://f.test/", "title": "F", "text": body, "force_evaluate": force }));
    assert!(!service.evaluate_page(forced(false)).await.cached);
    assert!(!service.evaluate_page(forced(true)).await.cached, "force_evaluate must skip the cache");
    assert_eq!(mock.calls().len(), 2);
    assert!(service.evaluate_page(forced(false)).await.cached);
    assert_eq!(mock.calls().len(), 2);
}

async fn wait_for_calls(mock: &MockGlide, n: usize) {
    let started = Instant::now();
    while mock.calls().len() < n {
        assert!(started.elapsed() < Duration::from_secs(10), "glide never got call {n}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

type Run = tokio::task::JoinHandle<EvaluationRecord>;

fn run(service: &std::sync::Arc<DaemonService>, url: &str, text: &str) -> Run {
    let (service, req) = (service.clone(), page(url, "Account", text));
    tokio::spawn(async move { service.evaluate_page(req).await })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn in_flight_dedupe_uses_domain_content_and_rules_key_and_never_leaks() {
    let key = |domain: &str, body: &str, rules: u64| PageKey::new(domain, TITLE, body, rules).flight_key();
    assert_eq!(key("a.test", "same", 1), key("a.test", "same", 1));
    assert_ne!(key("a.test", "same", 1), key("b.test", "same", 1));
    assert_ne!(key("a.test", "same", 1), key("a.test", "other", 1));
    assert_ne!(key("a.test", "same", 1), key("a.test", "same", 2));

    let mock = MockGlide::new();
    let service = mock.service_with_nsfw();
    mock.delay(Some(0.6));
    let signed_in = body_text("inbox", 40);
    let first = run(&service, "https://mail.test/", &signed_in);
    wait_for_calls(&mock, 1).await;
    assert_eq!(service.in_flight_len(), 1);
    let second = run(&service, "https://mail.test/", &signed_in);
    let (a, b) = (first.await.unwrap(), second.await.unwrap());
    assert_eq!(mock.calls().len(), 1, "two identical pages at once must share one glide call");
    assert_eq!((a.verdict.as_str(), b.verdict.as_str(), a.cached, b.cached), ("ALLOW", "ALLOW", false, true));

    let first = run(&service, "https://mail.test/", &body_text("welcome", 40));
    wait_for_calls(&mock, 2).await;
    let second = run(&service, "https://mail.test/", &body_text("signin", 40));
    let (a, b) = (first.await.unwrap(), second.await.unwrap());
    assert_eq!(mock.calls().len(), 3, "two different pages at one URL need two calls");
    assert!(!a.cached && !b.cached);

    mock.answer_website(BLOCK_WEBSITE);
    mock.crash_once();
    let crashing = body_text("crash", 40);
    let first = run(&service, "https://mail.test/", &crashing);
    wait_for_calls(&mock, 4).await;
    let waited = Instant::now();
    let second = run(&service, "https://mail.test/", &crashing);
    let (a, b) = (first.await.unwrap(), second.await.unwrap());
    assert!(waited.elapsed() < Duration::from_secs(10), "a waiter stayed stuck after the lead crashed");
    assert_eq!((a.verdict.as_str(), a.cached), ("ALLOW", false), "a crashed lead allows the page");
    assert_eq!((b.verdict.as_str(), b.cached), ("BLOCK", false), "the released waiter must run the page itself");
    assert_eq!(service.in_flight_len(), 0, "a key leaked");
    mock.delay(None);
    let later = Instant::now();
    let c = service.evaluate_page(page("https://mail.test/", "Account", &crashing)).await;
    assert!(c.cached && later.elapsed() < Duration::from_secs(1));

    let flights: InFlight<u32> = InFlight::new();
    let fk = key("p.test", "panic", 1);
    let (Flight::Lead(lead), Flight::Wait(rx)) = (flights.join(fk.clone()), flights.join(fk.clone())) else {
        panic!("first join must lead and second must wait");
    };
    let crashed = std::thread::spawn(move || {
        let _lead = lead;
        panic!("worker panicked on purpose");
    });
    assert!(crashed.join().is_err());
    assert_eq!(wait_for(rx, Duration::from_secs(5)).await, Waited::Released);
    assert!(flights.is_empty(), "a panicked lead leaked its key");
    let (Flight::Lead(lead), Flight::Wait(rx)) = (flights.join(fk.clone()), flights.join(fk)) else {
        panic!("the key must be free again");
    };
    lead.finish(7);
    assert_eq!(wait_for(rx, Duration::from_secs(5)).await, Waited::Done(7));
    assert!(flights.is_empty());
}
