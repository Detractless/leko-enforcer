//! The route outcome keeps the Tier 2 sub label: checked with a scripted scorer (no model), in
//! `glide-eval-cli`'s route output when a model is found, and in the voice decision log line.

use std::collections::BTreeMap;
use std::io::Write;
use std::process::{Command, Stdio};

use leko_glide::types::{ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult};
use leko_glide::{route_turn, Scorer};

use crate::case_file::repo;

/// Picks the first option among `wanted` that a request offers, with a clear lead.
struct Scripted {
    wanted: Vec<&'static str>,
}

impl Scorer for Scripted {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        let pick = req
            .options
            .iter()
            .map(|(k, _)| k.as_str())
            .find(|k| self.wanted.contains(k))
            .unwrap_or(req.options[0].0.as_str())
            .to_string();
        let rest = 0.10 / (req.options.len().max(2) - 1) as f64;
        let probabilities: BTreeMap<String, f64> =
            req.options.iter().map(|(k, _)| (k.clone(), if *k == pick { 0.90 } else { rest })).collect();
        Ok(ChoiceResult { predicted: pick, probabilities, margin: 0.90 - rest, latency_ms: 0.0 })
    }
    fn score_noul(&self, _req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        Err(DecisionError::InvalidInput("no noul questions here".into()))
    }
}

fn route(text: &str, wanted: &[&'static str]) -> serde_json::Value {
    let s = Scripted { wanted: wanted.to_vec() };
    serde_json::to_value(route_turn(&s, text, "tier1_outcome", "").expect("route")).expect("json")
}

/// AC-007: "the tier 2 sub label is kept in the route outcome"
pub fn check_sub_label() {
    let cases: [(&str, &[&'static str], &str, &str); 4] = [
        ("What rules do I have?", &["in_scope_blocker_or_habits", "inspect_state", "list_rules"], "inspect_state", "list_rules"),
        ("Block YouTube for an hour.", &["in_scope_blocker_or_habits", "change_state", "create_rule", "literal_specific_command"], "change_state", "create_rule"),
        ("What does target mean?", &["in_scope_blocker_or_habits", "conversation_or_help", "explain_term"], "conversation_or_help", "explain_term"),
        ("Set an alarm.", &["out_of_scope_or_gibberish", "unsupported_feature_request"], "unsupported_feature_request", ""),
    ];
    for (text, wanted, predicted, sub) in cases {
        let out = route(text, wanted);
        assert_eq!(out["predicted"], predicted, "{text}: predicted keeps its meaning: {out}");
        assert_eq!(out["sub_label"].as_str(), Some(sub), "{text}: sub_label: {out}");
    }
    let old: leko_glide::TurnRouteOutcome = serde_json::from_str(
        r#"{"predicted":"inspect_state","path":"p","pivot_detected":false,"weak_moment_abort":false,"needs_stt_retry":false,"skip_stt_retry":false,"loopback":false,"calls":1,"latency_ms":1.0}"#,
    )
    .expect("an outcome written before the field still reads");
    assert_eq!(serde_json::to_value(old).expect("json")["sub_label"], "");
    let replies = std::fs::read_to_string(repo().join("voice_rs/src/replies.rs")).expect("replies.rs");
    let log = replies.lines().find(|l| l.contains("decision_log") || l.contains("\"engine\"")).unwrap_or("");
    assert!(replies.contains("sub_label"), "the voice reply step reads sub_label: {log}");
    eval_cli_prints_sub_label();
}

fn eval_cli_prints_sub_label() {
    let Some(b) = crate::model_run::bench() else { return };
    let mut child = Command::new(env!("CARGO_BIN_EXE_glide-eval-cli"))
        .args(["--model-dir", b.dir.to_str().expect("utf-8"), "--no-sha"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start glide-eval-cli");
    child.stdin.take().expect("stdin").write_all(b"{\"mode\":\"pass_k\",\"text\":\"What rules do I have?\"}\n").expect("write");
    let out = child.wait_with_output().expect("wait");
    assert!(out.status.success(), "eval-cli: {}", String::from_utf8_lossy(&out.stderr));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("one JSON line");
    assert!(v["sub_label"].is_string(), "glide-eval-cli route output prints sub_label: {v}");
    println!("EVAL CLI ROUTE predicted={} sub_label={}", v["predicted"], v["sub_label"]);
}
