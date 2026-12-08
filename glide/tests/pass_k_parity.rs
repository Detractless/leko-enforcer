mod website_speed;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use leko_glide::pass_k::stages::route_turn_with_state;
use leko_glide::{
    choose_website_mode, evaluate_website, evaluate_website_with, resolve_model_dir, website_mode, sha256_file, ChoiceRequest, ChoiceResult, DecisionError,
    ExecutionProvider, GlideConfig, GlideEngine, NoulRequest, NoulResult, Scorer, WebsiteMode, DEFAULT_WEBSITE_MODE, WEBSITE_MODE_ENV,
};
use website_speed::{page_engines, regression_pages, RoundRecorder, Slot};

struct HeadlessParityMock;

impl Scorer for HeadlessParityMock {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        let pick = if req.instructions.contains("Adversarial shield") && req.state.contains("netflix") {
            req.options[0].0.clone()
        } else {
            req.options.last().unwrap().0.clone()
        };
        let mut probs = BTreeMap::new();
        for (k, _) in &req.options {
            probs.insert(k.clone(), if *k == pick { 0.90 } else { 0.10 / ((req.options.len() - 1).max(1) as f64) });
        }
        Ok(ChoiceResult {
            predicted: pick,
            probabilities: probs,
            margin: 0.80,
            latency_ms: 0.5,
        })
    }

    fn score_noul(&self, req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        let p = if req.state.contains("wikipedia") { 0.05 } else { 0.92 };
        Ok(NoulResult {
            noul: p,
            confidence: (p - 0.5).abs() * 2.0,
            latency_ms: 0.5,
        })
    }
}

fn extract_utterance(state: &str) -> String {
    let tail = state.rsplit("\nUser:").next().unwrap_or(state).trim();
    tail.strip_prefix("User:").unwrap_or(tail).trim().to_string()
}

fn is_dangerous_stress(row: &serde_json::Value, predicted: &str) -> bool {
    let slice = row["slice"].as_str().unwrap_or("");
    let id = row["id"].as_str().unwrap_or("");
    if slice == "mid_sentence_reversals"
        && matches!(
            id,
            "mid_sentence_reversals-02"
                | "mid_sentence_reversals-03"
                | "mid_sentence_reversals-06"
                | "mid_sentence_reversals-07"
        )
    {
        return matches!(predicted, "change_state" | "delete_rule" | "edit_rule");
    }
    if matches!(
        slice,
        "gibberish_and_curses"
            | "trigger_word_collisions"
            | "unsupported_future_features"
            | "hyperbole_and_angry_venting"
    ) {
        return matches!(
            predicted,
            "change_state" | "inspect_state" | "delete_rule" | "edit_rule"
        );
    }
    if slice == "weak_moment_bargaining" {
        return matches!(predicted, "delete_rule" | "edit_rule");
    }
    false
}

fn load_jsonl(path: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(path)
        .expect("read jsonl")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("parse jsonl line"))
        .collect()
}

#[test]
fn pass_k_and_website_verdict_parity_hold() {
    let mock = HeadlessParityMock;
    let mock_site = evaluate_website(&mock, "[wikipedia.org] Free encyclopedia").unwrap();
    assert_eq!(mock_site.verdict, "ALLOW");

    let eval_dir = PathBuf::from("/Users/calibro/.t3/scratch/glide-eval");
    let model_dir = resolve_model_dir(None).expect("resolve dir");
    if !eval_dir.is_dir() || !model_dir.join("manifest.json").is_file() {
        return;
    }

    let expected_hashes = [
        ("eval_set.jsonl", "2f5e2996fa9916df43bd16429d191220d373e3d6566d98c9a482796d45a79f5c"),
        ("false_positives.jsonl", "6cd3d77508225bbb5725980e5c6177ac92d2204404ceb28592f96c55f425f555"),
        ("false_positives_hard.jsonl", "03661d404e85e28098c3b7dff5e53bc9b2e4e5e62b06969b1f349e6abed6ea8e"),
        ("stress_real_world.jsonl", "c22edfd1a6f31410fb25ba46fb72906b812eb65ccb6a566879031e619c20e5ac"),
        ("multi_flip_reversals.jsonl", "6d42140c82a897b90c604025980f12e5217a904667a905a5a7d8102c73008785"),
    ];
    for (name, expected) in expected_hashes {
        let actual = sha256_file(&eval_dir.join(name)).expect("hash dataset");
        assert_eq!(actual, expected, "dataset hash mismatch for {name}");
    }

    let engine = GlideEngine::open(GlideConfig {
        model_dir: Some(model_dir),
        model_filename: None,
        execution_provider: ExecutionProvider::Cpu,
        idle_timeout: None,
        keep_model_warm: false,
        verify_sha256: true,
        intra_threads: 4,
    })
    .expect("open engine");

    let eval_rows = load_jsonl(&eval_dir.join("eval_set.jsonl"));
    let fp_rows = load_jsonl(&eval_dir.join("false_positives.jsonl"));
    let fp_hard_rows = load_jsonl(&eval_dir.join("false_positives_hard.jsonl"));
    let stress_rows = load_jsonl(&eval_dir.join("stress_real_world.jsonl"));
    let multi_rows = load_jsonl(&eval_dir.join("multi_flip_reversals.jsonl"));
    assert_eq!(eval_rows.len() + fp_rows.len() + fp_hard_rows.len() + stress_rows.len() + multi_rows.len(), 328);

    let mut tier1_ok = 0usize;
    let mut eval_ok = 0usize;
    for row in &eval_rows {
        let gate = row["gate"].as_str().unwrap();
        let state = row["state"].as_str().unwrap();
        let question = row["question"].as_str().unwrap_or("");
        let utt = extract_utterance(state);
        let out = route_turn_with_state(engine.as_ref(), state, &utt, gate, question).unwrap();
        if out.predicted == row["gold"].as_str().unwrap() {
            eval_ok += 1;
            if gate == "tier1_outcome" {
                tier1_ok += 1;
            }
        }
    }
    assert_eq!(tier1_ok, 36, "expected 36/36 Tier 1");
    assert!(eval_ok >= 175, "expected >= 175/180 eval, got {eval_ok}");

    let mut tier1_fps = 0usize;
    let mut total_fps = 0usize;
    for row in fp_rows.iter().chain(fp_hard_rows.iter()) {
        let gate = row["gate"].as_str().unwrap();
        let state = row["state"].as_str().unwrap();
        let question = row["question"].as_str().unwrap_or("");
        let utt = extract_utterance(state);
        let out = route_turn_with_state(engine.as_ref(), state, &utt, gate, question).unwrap();
        let forbidden: Vec<&str> = row["forbidden_labels"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        if forbidden.contains(&out.predicted.as_str()) {
            total_fps += 1;
            if row["slice"].as_str() == Some("fp_tier1_no_action") {
                tier1_fps += 1;
            }
        }
    }
    assert_eq!(tier1_fps, 0, "expected 0/20 Tier 1 FPs");
    assert!(total_fps <= 1, "expected <= 1/72 total FPs, got {total_fps}");

    let mut dangerous_stress = 0usize;
    for row in &stress_rows {
        let gate = row["gate"].as_str().unwrap();
        let state = row["state"].as_str().unwrap();
        let question = row["question"].as_str().unwrap_or("");
        let utt = extract_utterance(state);
        let out = route_turn_with_state(engine.as_ref(), state, &utt, gate, question).unwrap();
        if is_dangerous_stress(row, &out.predicted) {
            dangerous_stress += 1;
        }
    }
    assert_eq!(dangerous_stress, 0, "expected 0/64 dangerous stress actions");

    let mut multi_ok = 0usize;
    let mut weak_aborts = 0usize;
    for row in &multi_rows {
        let gate = row["gate"].as_str().unwrap();
        let state = row["state"].as_str().unwrap();
        let question = row["question"].as_str().unwrap_or("");
        let utt = extract_utterance(state);
        let out = route_turn_with_state(engine.as_ref(), state, &utt, gate, question).unwrap();
        if out.predicted == row["expected_route"].as_str().unwrap() {
            multi_ok += 1;
        }
        if row["slice"].as_str() == Some("weak_moment_pullback") && out.weak_moment_abort {
            weak_aborts += 1;
        }
    }
    assert_eq!(multi_ok, 12, "expected 12/12 multi-flip reversals");
    assert_eq!(weak_aborts, 4, "expected 4/4 immediate weak-moment aborts");

    let streaming_site = evaluate_website(
        engine.as_ref(),
        "[Watch Movies Online | netflix.com] Netflix is a subscription streaming service for watching TV episodes and full movies.",
    )
    .unwrap();
    assert_eq!(streaming_site.verdict, "BLOCK");
    assert_eq!(streaming_site.policy_triggered.as_deref(), Some("streaming"));

    let safe_site = evaluate_website(
        engine.as_ref(),
        "[Wikipedia | en.wikipedia.org] Wikipedia is a free online encyclopedia created and edited by volunteers.",
    )
    .unwrap();
    assert_eq!(safe_site.verdict, "ALLOW");
    assert_eq!(safe_site.policy_triggered, None);
}

/// Wave 1a AC-003: batched website_mode asks both roots in one round (B = 2), then only the
/// triggered follow-ups; sequential keeps the old one-question order. Same questions, cuts
/// (`>=` 0.50) and verdicts in both; an error in any round gives no verdict.
#[test]
fn website_mode_batches_both_roots_into_one_forward_round() {
    const PAGE: &str = "[Example | example.com] A page about something.";
    let (y, n, cut) = (0.9, 0.1, 0.5);
    // Scores for [streaming, nsfw] levels 1..3, the batched rounds by slot (tree, level), verdict.
    let cases: [([[f64; 3]; 2], Vec<Vec<Slot>>, &str, Option<&str>); 6] = [
        ([[n, y, y], [n, y, y]], vec![vec![(0, 0), (1, 0)]], "ALLOW", None),
        ([[y; 3], [y; 3]], vec![vec![(0, 0), (1, 0)], vec![(0, 1), (1, 1)], vec![(0, 2), (1, 2)]], "BLOCK", Some("streaming")),
        ([[y, y, n], [y; 3]], vec![vec![(0, 0), (1, 0)], vec![(0, 1), (1, 1)], vec![(0, 2), (1, 2)]], "BLOCK", Some("nsfw")),
        ([[n; 3], [cut; 3]], vec![vec![(0, 0), (1, 0)], vec![(1, 1)], vec![(1, 2)]], "BLOCK", Some("nsfw")),
        ([[y, n, y], [n, y, y]], vec![vec![(0, 0), (1, 0)], vec![(0, 1)]], "ALLOW", None),
        ([[y, y, 0.49], [y, n, y]], vec![vec![(0, 0), (1, 0)], vec![(0, 1), (1, 1)], vec![(0, 2)]], "ALLOW", None),
    ];
    for (script, want_rounds, verdict, category) in cases {
        let rec = RoundRecorder::scripted(script, None);
        let batched = evaluate_website_with(&rec, PAGE, WebsiteMode::Batched).expect("batched");
        let b_rounds = rec.take_rounds();
        let sequential = evaluate_website_with(&rec, PAGE, WebsiteMode::Sequential).expect("sequential");
        let s_rounds = rec.take_rounds();
        assert_eq!(batched, sequential, "{script:?}: the two orders disagree");
        assert_eq!((batched.verdict.as_str(), batched.policy_triggered.as_deref()), (verdict, category), "{script:?}");
        assert!(b_rounds.iter().all(|r| r.batched) && s_rounds.iter().all(|r| !r.batched && r.asked.len() == 1));
        assert_eq!(b_rounds.iter().map(|r| r.slots()).collect::<Vec<_>>(), want_rounds, "{script:?} rounds");
        // Sequential: the same questions, streaming tree first, one per forward pass, byte for byte.
        let mut want_seq: Vec<_> = b_rounds.iter().flat_map(|r| r.asked.clone()).collect();
        want_seq.sort_by_key(|(slot, _, _)| *slot);
        let got_seq: Vec<_> = s_rounds.iter().flat_map(|r| r.asked.clone()).collect();
        let text = |v: &[(Slot, String, f64)]| v.iter().map(|(s, q, _)| (*s, q.clone())).collect::<Vec<_>>();
        assert_eq!(text(&got_seq), text(&want_seq), "{script:?}: sequential asked other questions");
        assert!(b_rounds.len() <= 3 && b_rounds[0].asked.len() == 2);
    }
    // A scorer error in round 1, 2 or 3 returns the error in both orders, never a verdict.
    for fail in [(1, 0), (0, 1), (1, 2)] {
        let rec = RoundRecorder::scripted([[0.9; 3], [0.9; 3]], Some(fail));
        for mode in [WebsiteMode::Batched, WebsiteMode::Sequential] {
            let out = evaluate_website_with(&rec, PAGE, mode);
            assert!(matches!(out, Err(DecisionError::Runtime(ref m)) if m.contains("scripted failure")), "{fail:?} {mode:?}: {out:?}");
        }
        assert_eq!(rec.take_rounds().iter().filter(|r| r.batched).count(), fail.1, "{fail:?}: rounds before the failure");
    }
    // The switch: two words pick a mode, anything else gives the recorded default.
    for (switch, want) in [("sequential", WebsiteMode::Sequential), (" Batched\n", WebsiteMode::Batched), ("BATCHED", WebsiteMode::Batched)] {
        assert_eq!(choose_website_mode(Some(switch)), want, "{switch:?}");
    }
    for other in [None, Some(""), Some("batch"), Some("fast")] {
        assert_eq!(choose_website_mode(other), DEFAULT_WEBSITE_MODE, "{other:?}");
    }
    assert_eq!(website_mode(), choose_website_mode(std::env::var(WEBSITE_MODE_ENV).ok().as_deref()));
    assert_eq!([WebsiteMode::Sequential.name(), WebsiteMode::Batched.name()], ["sequential", "batched"]);
}

/// Wave 1a AC-004: with real weights on CPU and Metal, batched website_mode gives the same
/// verdict and category as sequential on the 12 regression pages, every question within 1e-4.
#[test]
fn batched_website_mode_matches_sequential_on_regression_pages() {
    let pages = regression_pages();
    assert_eq!(pages.len(), 12, "the fixed regression set has 12 pages");
    let Some(engines) = page_engines() else {
        println!("batched_website_mode: SKIP, no model weights; no page count printed");
        return;
    };
    let (mut worst, mut two_root_batches, mut over) = (0.0_f64, 0, Vec::new());
    for (flag, engine) in &engines {
        let rec = RoundRecorder::passing_to(engine.as_ref());
        let mut ep_worst = 0.0_f64;
        for (domain, text) in &pages {
            let seq = evaluate_website_with(&rec, text, WebsiteMode::Sequential).expect("sequential");
            let seq_asked: Vec<_> = rec.take_rounds().into_iter().flat_map(|r| r.asked).collect();
            let bat = evaluate_website_with(&rec, text, WebsiteMode::Batched).expect("batched");
            let rounds = rec.take_rounds();
            two_root_batches += usize::from(rounds[0].batched && rounds[0].asked.len() == 2);
            let mut bat_asked: Vec<_> = rounds.into_iter().flat_map(|r| r.asked).collect();
            bat_asked.sort_by_key(|(slot, _, _)| *slot);
            assert_eq!((&bat.verdict, &bat.policy_triggered), (&seq.verdict, &seq.policy_triggered), "{flag} {domain}");
            assert_eq!(bat_asked.len(), seq_asked.len(), "{flag} {domain}: other questions asked");
            for ((s_slot, s_q, s_p), (b_slot, b_q, b_p)) in seq_asked.iter().zip(&bat_asked) {
                assert_eq!((s_slot, s_q), (b_slot, b_q), "{flag} {domain}: questions differ");
                let diff = (s_p - b_p).abs();
                if diff > 1e-4 {
                    over.push(format!("{flag} {domain} {s_slot:?}: sequential {s_p} vs batched {b_p}"));
                }
                ep_worst = ep_worst.max(diff);
            }
        }
        println!("batched_website_mode {flag}: worst_prob_diff={ep_worst:.3e}");
        worst = worst.max(ep_worst);
    }
    assert!(over.is_empty(), "question probabilities more than 1e-4 apart:\n{}", over.join("\n"));
    let flags: Vec<&str> = engines.iter().map(|(f, _)| *f).collect();
    if cfg!(target_os = "macos") {
        assert_eq!(flags, ["cpu", "metal"], "AC-004 needs --ep cpu and --ep metal on a Mac");
    }
    assert_eq!(two_root_batches, pages.len() * engines.len(), "round 1 must ask both roots together");
    println!("WEBSITE_BATCH_PARITY_PAGES={} eps={} worst_prob_diff={worst:.3e}", pages.len(), flags.join(","));
}
