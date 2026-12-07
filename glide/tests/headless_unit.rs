use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use leko_glide::pass_k::pivot::extract_post_pivot_payload;
use leko_glide::pass_k::route_turn;
use leko_glide::tokenizer::{left_pad_sequences, truncate_and_wrap};
use leko_glide::{
    build_choice_result, build_noul_result, enforce_policy_invariants, evaluate_custom_rule_choice,
    evaluate_policy_pack, evaluate_website, softmax_slice, ChoiceRequest, ChoiceResult,
    DecisionError, NoulRequest, NoulResult, PolicyPackSpec, Prompter, Scorer,
    DEFAULT_CUSTOM_RULE_THRESHOLD,
};

struct MockScorer {
    calls: Arc<Mutex<Vec<String>>>,
}

impl MockScorer {
    fn new() -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl Scorer for MockScorer {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        self.calls
            .lock()
            .unwrap()
            .push(req.instructions.clone());
        let first = req.options[0].0.clone();
        let mut probs = BTreeMap::new();
        for (i, (k, _)) in req.options.iter().enumerate() {
            probs.insert(k.clone(), if i == 0 { 0.90 } else { 0.10 / ((req.options.len() - 1).max(1) as f64) });
        }
        if req.instructions.contains("Adversarial shield") && req.state.contains("netflix.com") {
            let target = req.options[0].0.clone();
            probs.insert(target.clone(), 0.95);
            probs.insert(req.options[1].0.clone(), 0.05);
            return Ok(ChoiceResult {
                predicted: target,
                probabilities: probs,
                margin: 0.90,
                latency_ms: 1.5,
            });
        }
        if req.state.contains("allow.example") && req.options.len() == 2 {
            let second = req.options[1].0.clone();
            probs.insert(req.options[0].0.clone(), 0.10);
            probs.insert(second.clone(), 0.90);
            return Ok(ChoiceResult {
                predicted: second,
                probabilities: probs,
                margin: 0.80,
                latency_ms: 1.5,
            });
        }
        Ok(ChoiceResult {
            predicted: first,
            probabilities: probs,
            margin: 0.80,
            latency_ms: 1.2,
        })
    }

    fn score_noul(&self, req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        self.calls
            .lock()
            .unwrap()
            .push(req.instructions.clone());
        let p_true = if req.state.contains("netflix.com") && req.instructions.contains("movies") {
            0.96
        } else {
            0.05
        };
        Ok(NoulResult {
            noul: p_true,
            confidence: (p_true - 0.5).abs() * 2.0,
            latency_ms: 1.1,
        })
    }
}

#[test]
fn headless_suite_runs_without_weights_gpu_or_network() {
    let prompter = Prompter::default_codes();
    let prompt = prompter
        .format_choice(&ChoiceRequest {
            state: "block youtube".to_string(),
            instructions: "Which intent?".to_string(),
            options: vec![
                ("change_state".to_string(), "Change rules".to_string()),
                ("inspect_state".to_string(), "Inspect rules".to_string()),
            ],
        })
        .expect("format choice");
    assert!(prompt.starts_with("<|im_start|>user\nContext:\nblock youtube"));
    assert!(prompt.ends_with("\n</think>\n\nAnswer: ("));

    let (noul_prompt, noul_keys) = prompter
        .format_noul(&NoulRequest {
            state: "netflix page".to_string(),
            instructions: "Is this streaming?".to_string(),
            true_label: None,
            false_label: None,
        })
        .expect("format noul");
    assert_eq!(noul_keys, vec!["true", "false"]);
    assert!(noul_prompt.contains("(A) true: Yes\n(B) false: No"));

    let long_ids: Vec<u32> = (100..9000).collect();
    let wrapped = truncate_and_wrap(&long_ids, 7999, 1024, 50281, 50282);
    assert_eq!(wrapped.len(), 7999);
    assert_eq!(wrapped[0], 50281);
    assert_eq!(wrapped[1], 100);
    assert_eq!(wrapped[1024], 1123);
    assert_eq!(wrapped[7997], 8999);
    assert_eq!(wrapped[7998], 50282);

    let (padded_ids, mask) = left_pad_sequences(&[vec![50281, 10, 50282], vec![50281, 10, 20, 30, 50282]], 50283);
    assert_eq!(padded_ids.shape(), &[2, 5]);
    assert_eq!(padded_ids[[0, 0]], 50283);
    assert_eq!(mask[[0, 0]], 0);
    assert_eq!(mask[[0, 2]], 1);

    let probs = softmax_slice(&[2.0, 1.0, 99.0], 2, 1.0).expect("softmax");
    assert!((probs[0] + probs[1] - 1.0).abs() < 1e-9);
    let choice_res = build_choice_result(&["a".into(), "b".into()], &[2.0, 0.0], 1.0, 1.0).unwrap();
    assert_eq!(choice_res.predicted, "a");
    let noul_res = build_noul_result(&[2.0, 0.0], 1.0, 1.0).unwrap();
    assert!(noul_res.noul > 0.8);

    assert!(extract_post_pivot_payload("never mind").unwrap().standalone_cancel);
    let pivot = extract_post_pivot_payload("block youtube actually wait no check my rules").unwrap();
    assert_eq!(pivot.final_payload, "check my rules");

    let scorer = MockScorer::new();
    let turn = route_turn(&scorer, "never mind", "tier1_outcome", "").unwrap();
    assert_eq!(turn.predicted, "gibberish_or_aborted");
    assert_eq!(turn.calls, 0);

    let blocked = evaluate_website(&scorer, "netflix.com watch movies").unwrap();
    assert_eq!(blocked.verdict, "BLOCK");
    assert_eq!(blocked.policy_triggered.as_deref(), Some("streaming"));
    assert!(!blocked.shadow_mode);
    assert!(!blocked.nsfw_overridable);

    let allowed = evaluate_website(&scorer, "allow.example docs").unwrap();
    assert_eq!(allowed.verdict, "ALLOW");

    assert!(enforce_policy_invariants(false, false, &["nsfw".to_string()]).is_ok());
    assert!(enforce_policy_invariants(true, false, &["nsfw".to_string()]).is_err());
    assert!(enforce_policy_invariants(false, true, &["nsfw".to_string()]).is_err());

    let pack: PolicyPackSpec = serde_json::from_str(
        r#"{"id":"games","effect":"block","tree":{"gate":{"instructions":"Is this games?"},"intent":{"instructions":"Game intent","signals":["arcade"]},"boundary":{"exempt_signals":["news"]}}}"#,
    )
    .unwrap();
    let pack_out = evaluate_policy_pack(&scorer, "allow.example", &pack).unwrap();
    assert_eq!(pack_out["matched"], serde_json::json!(false));
}

struct ThresholdChoiceScorer {
    violate_prob: f64,
    calls: Arc<Mutex<Vec<String>>>,
}

impl Scorer for ThresholdChoiceScorer {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        self.calls.lock().unwrap().push(req.instructions.clone());
        let mut probs = BTreeMap::new();
        probs.insert(req.options[0].0.clone(), self.violate_prob);
        probs.insert(req.options[1].0.clone(), 1.0 - self.violate_prob);
        Ok(ChoiceResult {
            predicted: req.options[0].0.clone(),
            probabilities: probs,
            margin: (2.0 * self.violate_prob - 1.0).abs(),
            latency_ms: 0.5,
        })
    }

    fn score_noul(&self, _req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        Ok(NoulResult {
            noul: 0.90,
            confidence: 0.80,
            latency_ms: 0.5,
        })
    }
}

#[test]
fn work_pack_skips_boundary_when_veto_disabled_and_custom_rule_uses_calibrated_choice() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let scorer = ThresholdChoiceScorer {
        violate_prob: 0.80,
        calls: Arc::clone(&calls),
    };
    let work_pack: PolicyPackSpec = serde_json::from_str(
        r#"{"id":"work","effect":"allow","tree":{"gate":{"instructions":"Work?","glide_threshold":0.4},"intent":{"instructions":"Shipping work?","signals":["code"],"glide_threshold":0.45},"boundary":{"exempt_signals":[],"veto_on_exempt":false}}}"#,
    )
    .unwrap();
    let out = evaluate_policy_pack(&scorer, "huggingface.co model repo", &work_pack).unwrap();
    assert_eq!(out["matched"], serde_json::json!(true));
    assert_eq!(out["scores"], serde_json::json!([0.9, 0.8, 1.0]));
    assert!(!calls.lock().unwrap().iter().any(|c| c.contains("policy scope")));

    let games_pack: PolicyPackSpec = serde_json::from_str(
        r#"{"id":"games","effect":"block","tree":{"gate":{"instructions":"Games?"},"intent":{"instructions":"Play?","signals":["arcade"]},"boundary":{"exempt_signals":["news"],"veto_on_exempt":true}}}"#,
    )
    .unwrap();
    calls.lock().unwrap().clear();
    let games_out = evaluate_policy_pack(&scorer, "arcade.example", &games_pack).unwrap();
    assert_eq!(games_out["matched"], serde_json::json!(true));
    assert!(calls.lock().unwrap().iter().any(|c| c.contains("policy scope")));

    let high_scorer = ThresholdChoiceScorer {
        violate_prob: 0.80,
        calls: Arc::new(Mutex::new(Vec::new())),
    };
    let rule_block =
        evaluate_custom_rule_choice(&high_scorer, "Lazada online shopping", "Block online shopping pages.", None)
            .unwrap();
    assert_eq!(rule_block["verdict"], serde_json::json!("BLOCK"));
    assert_eq!(rule_block["threshold"], serde_json::json!(DEFAULT_CUSTOM_RULE_THRESHOLD));

    let mid_scorer = ThresholdChoiceScorer {
        violate_prob: 0.35,
        calls: Arc::new(Mutex::new(Vec::new())),
    };
    let rule_mid =
        evaluate_custom_rule_choice(&mid_scorer, "Lazada online shopping", "Block online shopping pages.", None)
            .unwrap();
    assert_eq!(rule_mid["verdict"], serde_json::json!("ALLOW"));

    let low_scorer = ThresholdChoiceScorer {
        violate_prob: 0.20,
        calls: Arc::new(Mutex::new(Vec::new())),
    };
    let rule_allow =
        evaluate_custom_rule_choice(&low_scorer, "University lecture notes", "Block online shopping pages.", None)
            .unwrap();
    assert_eq!(rule_allow["verdict"], serde_json::json!("ALLOW"));
}

struct CaptureScorer {
    violate_prob: f64,
    seen: Mutex<Vec<(String, String, Vec<(String, String)>)>>,
}

impl Scorer for CaptureScorer {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        self.seen.lock().unwrap().push((req.state.clone(), req.instructions.clone(), req.options.clone()));
        let probs = BTreeMap::from([
            (req.options[0].0.clone(), self.violate_prob),
            (req.options[1].0.clone(), 1.0 - self.violate_prob),
        ]);
        Ok(ChoiceResult { predicted: req.options[0].0.clone(), probabilities: probs, margin: 0.0, latency_ms: 0.5 })
    }

    fn score_noul(&self, _req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        Ok(NoulResult { noul: 0.90, confidence: 0.80, latency_ms: 0.5 })
    }
}

#[test]
fn custom_rule_uses_general_wording_from_rule_text_and_default_cut_070() {
    assert_eq!(DEFAULT_CUSTOM_RULE_THRESHOLD, 0.70);
    let verdict_at = |prob: f64, cut: Option<f64>, rule: &str| {
        let scorer = CaptureScorer { violate_prob: prob, seen: Mutex::new(Vec::new()) };
        let out = evaluate_custom_rule_choice(&scorer, "[Coin Desk | coins.example] page facts", rule, cut).unwrap();
        let seen = scorer.seen.into_inner().unwrap();
        assert_eq!(seen.len(), 1, "one GLiDE call per rule");
        (out, seen.into_iter().next().unwrap())
    };

    let no_text = "No: the page is news, discussion, documentation, reference, or other content that does not itself do what this rule describes.";
    let odd_rule = "Block \"crypto\" {trading} pages,\nand token sales.";
    for rule in ["Block pages about cryptocurrency trading.", "Keep me off recipe blogs", odd_rule] {
        let (out, (state, instructions, options)) = verdict_at(0.70, None, rule);
        assert_eq!(state, "[Coin Desk | coins.example] page facts");
        assert_eq!(
            instructions,
            format!("Does this webpage violate the custom rule: {rule} Apply the descriptive distinction in the options.")
        );
        assert_eq!(options.len(), 2);
        assert_eq!(options[0].0, "violates_rule");
        assert_eq!(
            options[0].1,
            format!("Yes: the page itself is, offers, or promotes what this rule describes: {rule}")
        );
        assert_eq!(options[1].0, "does_not_violate_rule");
        assert_eq!(options[1].1, no_text, "the No option is the same for every rule");
        assert_eq!(out["verdict"], serde_json::json!("BLOCK"), "a score at the cut blocks");
        assert_eq!(out["threshold"], serde_json::json!(0.70));
    }

    let rule = "Block pages about cryptocurrency trading.";
    assert_eq!(verdict_at(0.69, None, rule).0["verdict"], serde_json::json!("ALLOW"));
    assert_eq!(verdict_at(0.35, None, rule).0["verdict"], serde_json::json!("ALLOW"));
    let (caller_cut, _) = verdict_at(0.35, Some(0.30), rule);
    assert_eq!(caller_cut["verdict"], serde_json::json!("BLOCK"), "a caller cut still wins over the default");
    assert_eq!(caller_cut["threshold"], serde_json::json!(0.30));
}
