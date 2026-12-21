use std::path::PathBuf;

use leko_glide::{
    resolve_model_dir, ChoiceRequest, ExecutionProvider, GlideConfig, GlideEngine, GlideTokenizer,
    NoulRequest, Prompter, Scorer,
};

#[test]
fn choice_and_noul_prompt_tokenization_and_scoring_match_reference() {
    let prompter = Prompter::default_codes();
    let choice_req = ChoiceRequest {
        state: "block youtube".to_string(),
        instructions: "Which broad outcome best matches the user's request?".to_string(),
        options: vec![
            (
                "change_state".to_string(),
                "The user is asking to make, alter, remove, or temporarily bypass a blocking setting.".to_string(),
            ),
            (
                "inspect_state".to_string(),
                "The user is asking to view or check current rules, limits, blocks, or passes.".to_string(),
            ),
        ],
    };
    let prompt = prompter.format_choice(&choice_req).expect("format choice");
    assert!(prompt.starts_with("<|im_start|>user\nContext:\nblock youtube\n\nQuestion: "));
    assert!(prompt.contains("(A) change_state: "));
    assert!(prompt.contains("(B) inspect_state: "));
    assert!(prompt.ends_with("Think it through briefly, then answer with the option letter only.<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\nAnswer: ("));

    let (noul_prompt, keys) = prompter
        .format_noul(&NoulRequest {
            state: "[netflix.com] Watch movies and TV series online".to_string(),
            instructions: "Is this page specifically about watching movies?".to_string(),
            true_label: None,
            false_label: None,
        })
        .expect("format noul");
    assert_eq!(keys, vec!["true", "false"]);
    assert!(noul_prompt.contains("(A) true: Yes\n(B) false: No"));

    let model_dir = resolve_model_dir(None).expect("resolve dir");
    if !model_dir.join("manifest.json").is_file() {
        return;
    }

    let tok = GlideTokenizer::from_file(&model_dir.join("tokenizer.json"), None).expect("tokenizer");
    let ids = tok.encode_single(&prompt).expect("encode");
    assert_eq!(ids.first().copied(), Some(50281));
    assert_eq!(ids.last().copied(), Some(50282));

    let engine = GlideEngine::open(GlideConfig {
        model_dir: Some(model_dir.clone()),
        execution_provider: ExecutionProvider::Cpu,
        idle_timeout: None,
        keep_model_warm: false,
        verify_sha256: true,
        intra_threads: 4,
        model_filename: None,
    })
    .expect("open real engine");

    let choice_res = engine.score_choice(&choice_req).expect("score choice");
    assert_eq!(choice_res.predicted, "change_state");
    assert!(choice_res.probabilities["change_state"] > 0.80);

    let noul_res = engine
        .score_noul(&NoulRequest {
            state: "[netflix.com] Netflix is a streaming service for watching movies and TV shows.".to_string(),
            instructions: "Is this page specifically about watching movies, films, television series, or full video episodes?".to_string(),
            true_label: None,
            false_label: None,
        })
        .expect("score noul");
    assert!(noul_res.noul > 0.50);

    // A folder with a q8 file runs the compressed weights, which have their own pinned scores.
    let pins = if model_dir.join("glide-0.4b-fp16.glidem-q8").is_file() {
        "tools/glide-export/parity_reference_q8.json"
    } else {
        "tools/glide-export/parity_reference.json"
    };
    let ref_fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join(pins);
    if ref_fixture.is_file() {
        let raw = std::fs::read_to_string(&ref_fixture).expect("read parity_reference.json");
        let parsed: serde_json::Value = serde_json::from_str(&raw).expect("parse parity_reference");
        if let Some(cases) = parsed["cases"].as_array() {
            for case in cases {
                let state = case["state"].as_str().unwrap();
                let instructions = case["instructions"].as_str().unwrap();
                let qtype = case["type"].as_str().unwrap();
                if qtype == "choice" {
                    let opts: Vec<(String, String)> = case["options"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|pair| {
                            (
                                pair[0].as_str().unwrap().to_string(),
                                pair[1].as_str().unwrap().to_string(),
                            )
                        })
                        .collect();
                    let res = engine
                        .score_choice(&ChoiceRequest {
                            state: state.to_string(),
                            instructions: instructions.to_string(),
                            options: opts,
                        })
                        .expect("score parity case");
                    let ref_probs = case["probabilities"].as_object().unwrap();
                    for (k, v) in ref_probs {
                        let diff = (res.probabilities[k] - v.as_f64().unwrap()).abs();
                        assert!(diff <= 0.01, "prob diff {diff} > 0.01 for {k}");
                    }
                } else if qtype == "noul" {
                    let res = engine
                        .score_noul(&NoulRequest {
                            state: state.to_string(),
                            instructions: instructions.to_string(),
                            true_label: None,
                            false_label: None,
                        })
                        .expect("score noul parity case");
                    let ref_noul = case["noul"].as_f64().unwrap();
                    let diff = (res.noul - ref_noul).abs();
                    assert!(diff <= 0.01, "noul diff {diff} > 0.01");
                }
            }
        }
    }
}
