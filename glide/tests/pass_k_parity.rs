use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use leko_glide::pass_k::stages::route_turn_with_state;
use leko_glide::{
    evaluate_website, resolve_model_dir, sha256_file, ChoiceRequest, ChoiceResult, DecisionError,
    ExecutionProvider, GlideConfig, GlideEngine, NoulRequest, NoulResult, Scorer,
};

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
