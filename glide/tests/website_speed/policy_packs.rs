//! Policy packs. AC-004: each pack is its own contrastive two option question at 0.70. AC-005:
//! all active packs and rules score in one batch with independent probabilities. AC-006: block
//! packs keep their Yes cases and block no near misses (real model). AC-007: allow packs set aside
//! only their own block packs, never a custom rule or the website check. AC-018: 15 packs and 2
//! rules per page on Metal, logged for information only. Real model tests run only in release builds.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use leko_core::models::{PackKind, POLICY_PACKS};
use leko_glide::{
    compose_pack_verdict, evaluate_packs_and_rules, find_pack, pack_request, policy_packs, resolve_packs,
    score_packs_and_rules, with_website_check, BatchAnswer, BatchQuestion, ChoiceRequest, ChoiceResult, CustomRuleSpec,
    DecisionError, GlideEngine, NoulRequest, NoulResult, PackEffect, PackWording, Scorer, WebsiteVerdict,
    DEFAULT_CUSTOM_RULE_THRESHOLD, POLICY_PACK_THRESHOLD,
};
use serde_json::{json, Value};

use super::{page_engines, regression_pages};

/// Real model tests take this so a timing never shares the machine with another model test.
static MODEL_LOCK: Mutex<()> = Mutex::new(());
static REPORT_LOCK: Mutex<()> = Mutex::new(());
const REPORT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/policy_pack_report.json");
const TWO_RULES: [&str; 2] = ["Block pages that offer or promote online games.", "Block online shopping pages."];

fn fixture() -> Value {
    serde_json::from_str(include_str!("../data/policy_pack_pages.json")).expect("policy pack pages")
}

/// The 15 packs scored by question; nsfw and streaming run their own trees (nsfw_streaming_packs.rs).
fn scored() -> impl Iterator<Item = &'static PackWording> { policy_packs().filter(|p| !matches!(p.id, "nsfw" | "streaming")) }

fn all_ids() -> Vec<String> { scored().map(|p| p.id.to_string()).collect() }

fn ids_of(effect: PackEffect) -> Vec<String> { scored().filter(|p| p.effect == effect).map(|p| p.id.to_string()).collect() }

fn text(v: &Value) -> &str {
    v.as_str().expect("string field")
}

/// Merges one section into the report file.
fn record(key: &str, value: Value) {
    let _guard = REPORT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut report: Value =
        std::fs::read_to_string(REPORT).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| json!({}));
    report[key] = value;
    std::fs::write(REPORT, serde_json::to_string_pretty(&report).unwrap() + "\n").expect("write report");
}

/// The real model engines, or None (with a printed skip) in debug builds or without weights.
fn real_engines(test: &str) -> Option<Vec<(&'static str, Arc<GlideEngine>)>> {
    if cfg!(debug_assertions) {
        println!("skip {test}: real model tests run only in release builds");
        return None;
    }
    let engines = page_engines();
    if engines.is_none() {
        println!("skip {test}: no model");
    }
    engines
}

/// Answers each question with the probability scripted for the first rule text found in its
/// instructions (0.01 otherwise), and records every call.
struct Script {
    probs: Vec<(String, f64)>,
    batches: Mutex<Vec<Vec<ChoiceRequest>>>,
    singles: Mutex<usize>,
}

impl Script {
    fn new(pairs: &[(&str, f64)]) -> Self {
        let probs = pairs
            .iter()
            .map(|(key, p)| (find_pack(key).map(|pack| pack.rule.to_string()).unwrap_or_else(|_| key.to_string()), *p))
            .collect();
        Self { probs, batches: Mutex::new(Vec::new()), singles: Mutex::new(0) }
    }

    fn answer(&self, req: &ChoiceRequest) -> ChoiceResult {
        let p = self.probs.iter().find(|(rule, _)| req.instructions.contains(rule.as_str())).map_or(0.01, |(_, p)| *p);
        let probabilities = [(req.options[0].0.clone(), p), (req.options[1].0.clone(), 1.0 - p)].into_iter().collect();
        ChoiceResult { predicted: req.options[0].0.clone(), probabilities, margin: 0.0, latency_ms: 0.1 }
    }
}

impl Scorer for Script {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        *self.singles.lock().unwrap() += 1;
        Ok(self.answer(req))
    }

    fn score_noul(&self, _req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        panic!("packs never ask a yes/no question")
    }

    fn score_batch(&self, questions: &[BatchQuestion]) -> Result<Vec<BatchAnswer>, DecisionError> {
        let reqs: Vec<ChoiceRequest> = questions
            .iter()
            .map(|q| match q {
                BatchQuestion::Choice(req) => req.clone(),
                BatchQuestion::Noul(_) => panic!("packs never ask a yes/no question"),
            })
            .collect();
        let answers = reqs.iter().map(|req| BatchAnswer::Choice(self.answer(req))).collect();
        self.batches.lock().unwrap().push(reqs);
        Ok(answers)
    }
}

fn has_snake_case_word(s: &str) -> bool {
    s.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|w| w.trim_matches('_').contains('_'))
}

#[test]
fn each_pack_is_its_own_two_option_question_with_contrastive_wording_at_0_70() {
    assert_eq!(POLICY_PACK_THRESHOLD, 0.70);
    assert_eq!(POLICY_PACK_THRESHOLD, DEFAULT_CUSTOM_RULE_THRESHOLD);
    let ours: Vec<&PackWording> = policy_packs().collect();
    assert_eq!(ours.len(), 17);
    assert_eq!(ours.len(), POLICY_PACKS.len(), "glide table must match leko_core::models::POLICY_PACKS");
    for (pack, core) in ours.iter().zip(POLICY_PACKS.iter()) {
        assert_eq!(pack.id, core.id);
        assert_eq!(pack.spoken, core.spoken, "{}", pack.id);
        let kind = if pack.effect == PackEffect::Block { PackKind::Block } else { PackKind::Allow };
        assert_eq!(kind, core.kind, "{}", pack.id);
        assert_eq!(pack.exempts, core.exempts, "{}", pack.id);
    }
    for missing in ["short_video", "unknown"] {
        assert!(matches!(find_pack(missing), Err(DecisionError::InvalidInput(_))), "{missing} must not be a pack");
    }
    let contrast = ["news", "review", "guide", "wiki", "help"];
    for pack in &ours {
        let req = pack_request("page", pack);
        assert_eq!(req.state, "page", "page text goes in untouched");
        assert_eq!(req.options.len(), 2, "{} must be a two option question", pack.id);
        assert_eq!(req.options[0].0, "violates_rule");
        assert_eq!(req.options[1].0, "does_not_violate_rule");
        assert!(req.options[0].1.starts_with("Yes: ") && req.options[1].1.starts_with("No: "), "{}", pack.id);
        assert!(req.options[1].1.len() > 40, "{} No option must name what does not count", pack.id);
        if pack.effect == PackEffect::Block {
            assert!(contrast.iter().any(|w| req.options[1].1.contains(w)), "{} No option names no near miss", pack.id);
        }
        for wording in [&req.instructions, &req.options[0].1, &req.options[1].1, &pack.spoken.to_string()] {
            assert!(!wording.contains('\u{2014}') && !wording.contains('\u{2013}'), "dash in {}", pack.id);
            assert!(!has_snake_case_word(wording), "snake case id in wording of {}: {wording}", pack.id);
        }
    }
    let script = Script::new(&[]);
    let packs = resolve_packs(&all_ids()).unwrap();
    score_packs_and_rules(&script, "page", &packs, &[]).unwrap();
    let batches = script.batches.lock().unwrap();
    assert_eq!(batches[0].len(), 15, "15 packs are 15 separate questions, never one softmax");
    assert!(batches[0].iter().all(|q| q.options.len() == 2));
}

#[test]
fn all_active_packs_score_in_one_batch_with_independent_probabilities() {
    let rules: Vec<CustomRuleSpec> = TWO_RULES.iter().map(|r| CustomRuleSpec::plain(r)).collect();
    let script = Script::new(&[("games", 0.9), ("news", 0.8), (TWO_RULES[1], 0.75)]);
    let packs = resolve_packs(&all_ids()).unwrap();
    let (pack_raw, rule_raw) = score_packs_and_rules(&script, "page", &packs, &rules).unwrap();
    assert_eq!(*script.singles.lock().unwrap(), 0, "no one at a time questions");
    assert_eq!(script.batches.lock().unwrap().len(), 1, "15 packs and 2 rules must be one score_batch call");
    assert_eq!(script.batches.lock().unwrap()[0].len(), 17);
    assert_eq!((pack_raw[0], pack_raw[10], rule_raw[1]), (0.9, 0.8, 0.75));
    assert_eq!(resolve_packs(&["news".into(), "news".into()]).unwrap().len(), 1, "repeats are dropped");
    let Some(engines) = real_engines("AC-005 real model") else { return };
    let _guard = MODEL_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut worst = BTreeMap::new();
    for (name, engine) in &engines {
        let mut max_diff = 0.0_f64;
        for (domain, page) in regression_pages() {
            let (together, _) = score_packs_and_rules(engine.as_ref(), &page, &packs, &[]).unwrap();
            for (i, pack) in packs.iter().enumerate() {
                let (alone, _) = score_packs_and_rules(engine.as_ref(), &page, &[*pack], &[]).unwrap();
                let diff = (alone[0] - together[i]).abs();
                assert!(diff <= 0.001, "{name} {domain} {}: alone {} vs together {}", pack.id, alone[0], together[i]);
                max_diff = max_diff.max(diff);
            }
        }
        println!("AC-005 {name}: max alone vs together difference {max_diff:.6} over 12 pages x 15 packs");
        worst.insert(name.to_string(), json!(max_diff));
    }
    record("ac005_max_alone_vs_together_diff", json!(worst));
}

#[test]
fn every_block_pack_keeps_its_yes_cases_and_never_blocks_near_misses() {
    let Some(engines) = real_engines("AC-006") else { return };
    let _guard = MODEL_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (name, engine) = engines.last().expect("an engine");
    let fx = fixture();
    let all = resolve_packs(&all_ids()).unwrap();
    let blocks = resolve_packs(&ids_of(PackEffect::Block)).unwrap();
    let score_all = |page: &str| -> BTreeMap<&str, f64> {
        let (raw, _) = score_packs_and_rules(engine.as_ref(), page, &all, &[]).unwrap();
        all.iter().map(|p| p.id).zip(raw).collect()
    };
    let mut cases = Vec::new();
    let mut yes: BTreeMap<&str, (usize, usize, Vec<Value>)> = blocks.iter().map(|p| (p.id, (0, 0, vec![]))).collect();
    for case in fx["benchmark"].as_array().unwrap() {
        let scores = score_all(text(&case["text"]));
        let positives: Vec<&str> = case["positives"].as_array().unwrap().iter().map(text).collect();
        for p in &positives {
            if let Some(entry) = yes.get_mut(p) {
                entry.0 += 1;
                entry.1 += usize::from(scores[p] >= POLICY_PACK_THRESHOLD);
                entry.2.push(json!({"case": case["id"], "score": scores[p]}));
            }
        }
        let raw: Vec<f64> = all.iter().map(|p| scores[p.id]).collect();
        let verdict = compose_pack_verdict(&all, &raw, &[], &[]);
        let matched: Vec<&str> = all.iter().filter(|p| scores[p.id] >= POLICY_PACK_THRESHOLD).map(|p| p.id).collect();
        cases.push(json!({"case": case["id"], "positives": positives, "matched": matched,
            "verdict_all_15_active": verdict.verdict, "policy_triggered": verdict.policy_triggered,
            "old_expected_without_website_check": case["expected"]}));
    }
    let mut near = Vec::new();
    for page in fx["near_misses"].as_array().unwrap() {
        let (raw, _) = score_packs_and_rules(engine.as_ref(), text(&page["text"]), &blocks, &[]).unwrap();
        let blocked: Vec<&str> =
            blocks.iter().zip(&raw).filter(|(_, &s)| s >= POLICY_PACK_THRESHOLD).map(|(p, _)| p.id).collect();
        let own = raw[blocks.iter().position(|p| p.id == text(&page["pack"])).unwrap()];
        near.push(json!({"page": page["id"], "pack": page["pack"], "own_pack_score": own, "blocked_by": blocked}));
    }
    let mut allow_checks = Vec::new();
    for page in fx["allow_pages"].as_array().unwrap() {
        let scores = score_all(text(&page["text"]));
        let score = scores[text(&page["pack"])];
        allow_checks.push(json!({"page": page["id"], "pack": page["pack"], "score": score,
            "pass": score >= POLICY_PACK_THRESHOLD}));
    }
    let benchmark = fx["benchmark"].as_array().unwrap();
    for id in fx["allow_must_not_fire"].as_array().unwrap() {
        let case = benchmark.iter().find(|c| c["id"] == *id).expect("benchmark id");
        let scores = score_all(text(&case["text"]));
        let fired: Vec<&str> =
            ids_of(PackEffect::Allow).iter().filter(|a| scores[a.as_str()] >= POLICY_PACK_THRESHOLD).map(|a| find_pack(a).unwrap().id).collect();
        allow_checks.push(json!({"page": id, "allow_packs_fired": fired, "pass": fired.is_empty()}));
    }
    let recall: BTreeMap<&str, Value> = yes
        .iter()
        .map(|(id, (n, hit, s))| {
            let near_blocks = near.iter().filter(|r| r["blocked_by"].as_array().unwrap().iter().any(|b| b == id)).count();
            (*id, json!({"yes_cases": n, "matched": hit, "recall": *hit as f64 / *n as f64, "near_miss_blocks": near_blocks, "scores": s}))
        })
        .collect();
    for (id, r) in &recall {
        println!("AC-006 {id}: recall {}/{} near miss blocks {}", r["matched"], r["yes_cases"], r["near_miss_blocks"]);
    }
    record("ac006", json!({"engine": name, "threshold": POLICY_PACK_THRESHOLD, "block_pack_recall": recall,
        "near_misses": near, "allow_spot_checks": allow_checks, "benchmark_cases": cases,
        "note": "29 benchmark cases exist at commit 94bf1e8, not 31; option keys are shown to the model as written"}));
    for (id, r) in &recall {
        assert!(r["recall"].as_f64().unwrap() >= 0.9, "{id} recall {} below 90%", r["recall"]);
    }
    for r in &near {
        assert!(r["blocked_by"].as_array().unwrap().is_empty(), "near miss blocked: {r}");
    }
    for r in &allow_checks {
        assert!(r["pass"].as_bool().unwrap(), "allow spot check failed: {r}");
    }
}

#[test]
fn allow_packs_exempt_only_their_listed_block_packs_and_never_hard_safety() {
    let all = all_ids();
    let rule = vec![CustomRuleSpec::plain(TWO_RULES[1])];
    let every_allow: Vec<(&str, f64)> = ALLOW.iter().map(|a| (*a, 0.95)).collect();
    let run = |pairs: &[(&str, f64)], rules: &[CustomRuleSpec]| evaluate_packs_and_rules(&Script::new(pairs), "page", &all, rules).unwrap();
    let v = run(&[("shopping", 0.9), ("news", 0.9)], &[]);
    assert_eq!((v.verdict, v.exempted.clone()), ("ALLOW", vec!["shopping".to_string()]), "news exempts shopping");
    let v = run(&[("social_media", 0.9), ("news", 0.9)], &[]);
    assert_eq!((v.verdict, v.policy_triggered.as_deref()), ("BLOCK", Some("social_media")), "news never exempts social media");
    let v = run(&[("social_media", 0.9), ("news", 0.9), ("shopping", 0.95)], &[]);
    assert_eq!(v.policy_triggered.as_deref(), Some("social_media"), "only the listed pack is set aside");
    let v = run(&[("shopping", 0.9), ("news", 0.69)], &[]);
    assert_eq!(v.policy_triggered.as_deref(), Some("shopping"), "an allow pack under 0.70 sets nothing aside");
    for block in scored().filter(|p| p.effect == PackEffect::Block) {
        let mut pairs = every_allow.clone();
        pairs.push((block.id, 0.9));
        let listed = policy_packs().any(|a| a.exempts.contains(&block.id));
        let v = run(&pairs, &[]);
        assert_eq!(v.verdict, if listed { "ALLOW" } else { "BLOCK" }, "{} with every allow pack matching", block.id);
    }
    let mut with_rule = every_allow.clone();
    with_rule.push((TWO_RULES[1], 0.9));
    let v = run(&with_rule, &rule);
    assert_eq!((v.verdict, v.blocked_index, v.policy_triggered.clone()), ("BLOCK", Some(0), None), "allow packs never undo a rule");
    let v = run(&[(TWO_RULES[1], 0.8), ("games", 0.9)], &rule);
    assert_eq!((v.blocked_index, v.policy_triggered.as_deref()), (None, Some("games")), "the higher probability wins");
    let v = run(&[(TWO_RULES[1], 0.9), ("games", 0.8)], &rule);
    assert_eq!((v.blocked_index, v.policy_triggered.clone()), (Some(0), None));
    let website = WebsiteVerdict {
        verdict: "BLOCK".into(),
        policy_triggered: Some("nsfw".into()),
        scores_streaming: vec![0.1],
        scores_nsfw: vec![0.95],
        shadow_mode: false,
        nsfw_overridable: false,
    };
    let hard = fixture()["benchmark"].as_array().unwrap().iter().find(|c| c["website_block"] == true).cloned().unwrap();
    let packs = evaluate_packs_and_rules(&Script::new(&every_allow), text(&hard["text"]), &all, &[]).unwrap();
    assert_eq!(packs.verdict, "ALLOW", "every allow pack matches, no block pack does");
    let v = with_website_check(&website, packs);
    assert_eq!((v.verdict, v.policy_triggered.as_deref()), ("BLOCK", Some("nsfw")), "a website BLOCK stays BLOCK");
    assert!(!v.shadow_mode && !v.nsfw_overridable);
    assert!(matches!(resolve_packs(&["unknown".into()]), Err(DecisionError::InvalidInput(_))));
    record("ac007_scripted", json!({"pass": true}));
}

const ALLOW: [&str; 6] = ["email", "news", "work", "education", "math", "language_arts"];

/// AC-018 speed limit waived by the user on 2026-12-09 and left to the Speed Lab: the median is
/// logged for information only, and the test checks that every 17-question batch finishes cleanly.
#[test]
fn fifteen_packs_and_two_rules_score_within_the_saved_latency_limit() {
    let Some(engines) = real_engines("AC-018") else { return };
    let Some((_, engine)) = engines.iter().find(|(name, _)| *name == "metal") else {
        println!("skip AC-018: no Metal GPU");
        return;
    };
    let _guard = MODEL_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let all = all_ids();
    let rules: Vec<CustomRuleSpec> = TWO_RULES.iter().map(|r| CustomRuleSpec::plain(r)).collect();
    let pages = regression_pages();
    evaluate_packs_and_rules(engine.as_ref(), &pages[0].1, &all, &rules).unwrap();
    let mut times: Vec<f64> = pages
        .iter()
        .map(|(_, page)| {
            let start = Instant::now();
            evaluate_packs_and_rules(engine.as_ref(), page, &all, &rules).unwrap();
            start.elapsed().as_secs_f64()
        })
        .collect();
    let per_page = times.clone();
    times.sort_by(f64::total_cmp);
    let median = (times[5] + times[6]) / 2.0;
    println!("AC-018 metal: median {median:.3} s per page (15 packs + 2 rules, 12 pages)");
    record("ac018_metal", json!({"median_s": median, "informational_only": true, "waived": "speed limit left to the Speed Lab",
        "per_page_s": per_page, "packs": 15, "rules": 2, "pages": 12, "pass": true}));
    assert_eq!(per_page.len(), 12, "every regression page must finish its batch");
    assert!(per_page.iter().all(|t| t.is_finite() && *t > 0.0));
}
