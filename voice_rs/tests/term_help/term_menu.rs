//! The "rule" term and the terms question: asked through the real turn path with a router that
//! picks the explain label, then answered by naming one of the six options.

use std::path::Path;
use std::sync::Arc;

use leko_glide::scoring::Scorer;
use leko_glide::{ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult};
use leko_voice::dialog::spec;
use leko_voice::dialog::term_help::terms;
use leko_voice::replies::handle_voice_turn_with_paths;
use serde_json::Value;

use crate::{assert_plain, KeywordRouter, NoStt, Said, Thread};

pub const RULE_SPOKEN: &str = "A rule tells Leko what to block and when. It has a target and a schedule, and can have a penalty, a pass and a seal.";
const OPTIONS: [(&str, &str); 6] = [("rule", "Rule"), ("target", "Target"), ("schedule", "Schedule"), ("penalty", "Penalty"), ("pass", "Pass"), ("seal", "Seal")];

/// Calls a sentence a help question and the help an explain request; everything else is the usual keyword router.
struct ExplainRouter(KeywordRouter);

impl Scorer for ExplainRouter {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        let Some(pick) = ["conversation_or_help", "explain_term"].into_iter().find(|p| req.options.iter().any(|(k, _)| k == p)) else {
            return self.0.score_choice(req);
        };
        let probabilities = req.options.iter().map(|(k, _)| (k.clone(), if k == pick { 0.9 } else { 0.1 / req.options.len() as f64 })).collect();
        Ok(ChoiceResult { predicted: pick.to_string(), probabilities, margin: 0.8, latency_ms: 0.0 })
    }

    fn score_noul(&self, _req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        Ok(NoulResult { noul: 0.1, confidence: 0.8, latency_ms: 0.0 })
    }
}

/// One turn through the real reply path with the explain router.
fn ask(thread: &mut Thread, text: &str) -> String {
    let tts = Said(Arc::clone(&thread.said));
    let none = Path::new("");
    let out = handle_voice_turn_with_paths(&ExplainRouter(KeywordRouter), &NoStt, &tts, &mut thread.ctx, &[], text, &thread.rules, none, none).unwrap();
    let reply = out.speech.unwrap_or_default();
    assert_plain(&reply);
    reply
}

fn file_terms() -> Vec<Value> {
    let json: Value = serde_json::from_str(terms::TERM_FILE).unwrap();
    json["terms"].as_array().unwrap().clone()
}

pub fn check_rule_term() {
    let rule = terms::by_id("rule").expect("rule is a term");
    assert_eq!(rule.spoken, RULE_SPOKEN);
    assert_eq!(rule.forms, ["rule", "rules"]);
    assert_eq!(terms::named("rules").map(|t| t.id.as_str()), Some("rule"));
    assert_eq!(terms::all().len(), 24, "23 ladder terms and rule");
    // Only rule is marked not to be underlined in the pill; the file says so in one field.
    let marked: Vec<String> = file_terms().iter().filter(|t| t["underline"] == Value::Bool(false)).map(|t| t["id"].as_str().unwrap().to_string()).collect();
    assert_eq!(marked, ["rule"]);
    // Asked by name, Maeve says the same definition.
    let mut thread = Thread::open();
    for form in ["rule", "rules"] {
        assert_eq!(thread.say(&format!("What does {form} mean?")), RULE_SPOKEN, "{form}");
    }
    assert!(terms::term_list().starts_with("rule, target"), "rule leads the list: {}", terms::term_list());
}

pub fn check_terms_question() {
    let menu = spec::say("terms.menu", &[]);
    assert_eq!(menu, "I can explain rule, target, schedule, penalty, pass and seal. Which one?");
    let node = spec::node("ask_term").expect("ask_term is a node");
    let ids: Vec<&str> = node.options.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, OPTIONS.map(|(id, _)| id), "six options in order");
    for (option, (_, label)) in node.options.iter().zip(OPTIONS) {
        assert_eq!(option.label, label);
    }
    for (id, label) in OPTIONS {
        let mut thread = Thread::open();
        assert_eq!(ask(&mut thread, "Explain a word for me please"), menu, "{id}: the question is asked");
        assert_eq!(thread.ctx.dialog.frame.open.as_deref(), Some("ask_term"), "{id}: the question stays open");
        let reply = ask(&mut thread, &label.to_lowercase());
        assert!(reply.starts_with(&terms::by_id(id).unwrap().spoken), "{id}: {reply}");
        assert_eq!(thread.ctx.dialog.frame.open, None, "{id}: answered");
    }
    // A word that is no option asks once more; the question is not lost.
    let mut thread = Thread::open();
    ask(&mut thread, "Explain a word for me please");
    assert_eq!(ask(&mut thread, "banana"), menu);
    assert_eq!(thread.ctx.dialog.frame.open.as_deref(), Some("ask_term"));
}
