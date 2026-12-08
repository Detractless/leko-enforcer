//! Wave 2 custom_rules mode. AC-009: one batch gives the one-at-a-time scores (CPU and Metal, the
//! 12 regression pages, a 3 rule mix) and a rule with no descriptions asks today's question byte
//! for byte. AC-010: descriptions replace only that rule's option text.

use std::collections::BTreeMap;
use std::sync::Mutex;

use leko_glide::{
    custom_rule_request, custom_rules_request, evaluate_custom_rules, score_custom_rules, BatchAnswer, BatchQuestion,
    ChoiceRequest, ChoiceResult, CustomRuleSpec, DecisionError, NoulRequest, NoulResult, Scorer,
    DEFAULT_CUSTOM_RULE_THRESHOLD,
};

use super::{page_engines, regression_pages};

/// The 3 rule mix: the regression set's games, shopping and streaming rules, in that order.
const RULE_MIX: [&str; 3] = [
    "Block pages that offer or promote online games.",
    "Block online shopping pages.",
    "Block sports or entertainment streaming services.",
];

/// Records every call: `true` for a `score_batch` call, `false` for a single question, with the
/// choice requests it was asked. Each rule's score is scripted by its position in the call.
struct CallRecorder {
    script: Vec<f64>,
    calls: Mutex<Vec<(bool, Vec<ChoiceRequest>)>>,
}

impl CallRecorder {
    fn new(script: &[f64]) -> Self {
        Self { script: script.to_vec(), calls: Mutex::new(Vec::new()) }
    }

    fn answer(&self, at: usize, req: &ChoiceRequest) -> ChoiceResult {
        let p = self.script[at];
        let probabilities: BTreeMap<String, f64> =
            [(req.options[0].0.clone(), p), (req.options[1].0.clone(), 1.0 - p)].into_iter().collect();
        ChoiceResult { predicted: req.options[0].0.clone(), probabilities, margin: 0.0, latency_ms: 0.1 }
    }

    fn calls(&self) -> Vec<(bool, Vec<ChoiceRequest>)> {
        std::mem::take(&mut *self.calls.lock().unwrap())
    }
}

impl Scorer for CallRecorder {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        self.calls.lock().unwrap().push((false, vec![req.clone()]));
        Ok(self.answer(0, req))
    }

    fn score_noul(&self, _req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        panic!("custom rules never ask a yes/no question")
    }

    fn score_batch(&self, questions: &[BatchQuestion]) -> Result<Vec<BatchAnswer>, DecisionError> {
        let reqs: Vec<ChoiceRequest> = questions
            .iter()
            .map(|q| match q {
                BatchQuestion::Choice(req) => req.clone(),
                BatchQuestion::Noul(_) => panic!("custom rules never ask a yes/no question"),
            })
            .collect();
        let answers = reqs.iter().enumerate().map(|(at, req)| BatchAnswer::Choice(self.answer(at, req))).collect();
        self.calls.lock().unwrap().push((true, reqs));
        Ok(answers)
    }
}

fn same_request(a: &ChoiceRequest, b: &ChoiceRequest) -> bool {
    a.state == b.state && a.instructions == b.instructions && a.options == b.options
}

fn spec(rule: &str, yes: Option<&str>, no: Option<&str>, threshold: Option<f64>) -> CustomRuleSpec {
    CustomRuleSpec {
        rule: rule.to_string(),
        yes_description: yes.map(str::to_string),
        no_description: no.map(str::to_string),
        threshold,
    }
}

/// Today's exact wording, written out so a drift in `custom_rule_request` itself fails too.
fn todays_request(text: &str, rule: &str) -> ChoiceRequest {
    ChoiceRequest {
        state: text.to_string(),
        instructions: format!("Does this webpage violate the custom rule: {rule} Apply the descriptive distinction in the options."),
        options: vec![
            ("violates_rule".to_string(), format!("Yes: the page itself is, offers, or promotes what this rule describes: {rule}")),
            (
                "does_not_violate_rule".to_string(),
                "No: the page is news, discussion, documentation, reference, or other content that does not itself do what this rule describes.".to_string(),
            ),
        ],
    }
}

/// The verdict rules in order: index of the first score at or over its cut.
fn first_block(scores: &[f64], cuts: &[f64]) -> Option<usize> {
    scores.iter().zip(cuts).position(|(s, c)| s >= c)
}

#[test]
fn batched_custom_rules_match_sequential_scores_on_cpu_and_metal() {
    let pages = regression_pages();
    assert_eq!(pages.len(), 12, "the fixed regression set has 12 pages");
    let specs: Vec<CustomRuleSpec> = RULE_MIX.iter().map(|r| CustomRuleSpec::plain(r)).collect();

    // Default prompts: the batch asks today's question for every rule, byte for byte.
    for (_, text) in &pages {
        for (rule, s) in RULE_MIX.iter().zip(&specs) {
            let built = custom_rules_request(text, s);
            assert!(same_request(&built, &custom_rule_request(text, rule)), "default prompt differs from custom_rule");
            assert!(same_request(&built, &todays_request(text, rule)), "default prompt text drifted");
        }
    }

    // Scripted scorer: one score_batch call for all rules, in order, first rule over its cut wins.
    let rec = CallRecorder::new(&[0.2, 0.71, 0.95]);
    let out = evaluate_custom_rules(&rec, "page", &specs).expect("scripted batch");
    let calls = rec.calls();
    assert_eq!(calls.len(), 1, "R rules must cost one call");
    assert!(calls[0].0, "the one call must be score_batch");
    for (asked, rule) in calls[0].1.iter().zip(RULE_MIX) {
        assert!(same_request(asked, &todays_request("page", rule)), "rows out of order");
    }
    assert_eq!((out.verdict, out.blocked_index), ("BLOCK", Some(1)), "the earlier blocking rule wins");
    assert_eq!(out.scores, vec![0.2, 0.71, 0.95]);
    assert_eq!(out.thresholds, vec![DEFAULT_CUSTOM_RULE_THRESHOLD; 3]);
    let strict = [spec(RULE_MIX[0], None, None, Some(0.1)), specs[1].clone()];
    let out = evaluate_custom_rules(&CallRecorder::new(&[0.2, 0.9]), "page", &strict).expect("own threshold");
    assert_eq!(out.blocked_index, Some(0), "a rule's own threshold is its cut");
    let rec = CallRecorder::new(&[0.5]);
    let out = evaluate_custom_rules(&rec, "page", &[]).expect("no rules");
    assert_eq!((out.verdict, out.blocked_index, rec.calls().len()), ("ALLOW", None, 0), "no rules, no forward pass");

    let Some(engines) = page_engines() else {
        println!("batched_custom_rules: SKIP real weights, none found; scripted checks passed");
        return;
    };
    let cuts: Vec<f64> = specs.iter().map(CustomRuleSpec::cut).collect();
    let (mut worst, mut over, mut blocks) = (0.0_f64, Vec::new(), 0usize);
    for (flag, engine) in &engines {
        let mut ep_worst = 0.0_f64;
        for (domain, text) in &pages {
            let batched = score_custom_rules(engine.as_ref(), text, &specs).expect("batched rules");
            let one_at_a_time: Vec<f64> = RULE_MIX
                .iter()
                .map(|rule| engine.score_choice(&custom_rule_request(text, rule)).expect("one rule").probabilities["violates_rule"])
                .collect();
            for ((rule, b), s) in RULE_MIX.iter().zip(&batched).zip(&one_at_a_time) {
                let diff = (b - s).abs();
                if diff > 1e-4 {
                    over.push(format!("{flag} {domain} {rule}: one at a time {s} vs batched {b}"));
                }
                assert_eq!(*b >= DEFAULT_CUSTOM_RULE_THRESHOLD, *s >= DEFAULT_CUSTOM_RULE_THRESHOLD, "{flag} {domain} {rule}");
                ep_worst = ep_worst.max(diff);
            }
            let verdict = evaluate_custom_rules(engine.as_ref(), text, &specs).expect("verdict");
            assert_eq!(verdict.blocked_index, first_block(&one_at_a_time, &cuts), "{flag} {domain}: other first block");
            blocks += usize::from(verdict.blocked_index.is_some());
        }
        println!("batched_custom_rules {flag}: worst_prob_diff={ep_worst:.3e}");
        worst = worst.max(ep_worst);
    }
    assert!(over.is_empty(), "rule scores more than 1e-4 apart:\n{}", over.join("\n"));
    let flags: Vec<&str> = engines.iter().map(|(f, _)| *f).collect();
    if cfg!(target_os = "macos") {
        assert_eq!(flags, ["cpu", "metal"], "AC-009 needs --ep cpu and --ep metal on a Mac");
    }
    assert!(blocks > 0 && blocks < pages.len() * engines.len(), "the mix should both block and allow pages");
    println!(
        "CUSTOM_RULES_BATCH_PARITY_PAGES={} rules={} eps={} worst_prob_diff={worst:.3e} blocked={blocks}",
        pages.len(),
        RULE_MIX.len(),
        flags.join(",")
    );
}

#[test]
fn custom_rule_descriptions_replace_only_the_option_text() {
    let text = "[Shop | shop.example] Buy shoes today.";
    let rule = RULE_MIX[1];
    let plain = todays_request(text, rule);

    let both = custom_rules_request(text, &spec(rule, Some("  sells goods in a cart  "), Some("only talks about shops"), None));
    assert_eq!(both.state, plain.state);
    assert_eq!(both.instructions, plain.instructions, "a description must not reach the instruction line");
    assert_eq!(
        both.options,
        vec![
            ("violates_rule".to_string(), "Yes: sells goods in a cart".to_string()),
            ("does_not_violate_rule".to_string(), "No: only talks about shops".to_string()),
        ]
    );
    let yes_only = custom_rules_request(text, &spec(rule, Some("sells goods"), None, None));
    assert_eq!(yes_only.options[0].1, "Yes: sells goods");
    assert_eq!(yes_only.options[1], plain.options[1], "no_description unset keeps today's No text");
    let no_only = custom_rules_request(text, &spec(rule, None, Some("reviews"), None));
    assert_eq!(no_only.options[0], plain.options[0], "yes_description unset keeps today's Yes text");
    assert_eq!(no_only.options[1].1, "No: reviews");
    let blank = custom_rules_request(text, &spec(rule, Some("   "), Some(""), None));
    assert!(same_request(&blank, &plain), "blank descriptions keep today's question");

    // In a batch, only the described rule's options change; its neighbours ask today's question.
    let specs = [
        CustomRuleSpec::plain(RULE_MIX[0]),
        spec(rule, Some("sells goods in a cart"), Some("only talks about shops"), None),
        CustomRuleSpec::plain(RULE_MIX[2]),
    ];
    let rec = CallRecorder::new(&[0.1, 0.1, 0.1]);
    score_custom_rules(&rec, text, &specs).expect("batch");
    let calls = rec.calls();
    assert_eq!(calls.len(), 1);
    let asked = &calls[0].1;
    assert!(same_request(&asked[0], &todays_request(text, RULE_MIX[0])), "rule 1 changed");
    assert!(same_request(&asked[1], &both), "rule 2 lost its descriptions");
    assert!(same_request(&asked[2], &todays_request(text, RULE_MIX[2])), "rule 3 changed");

    // The daemon's JSON: descriptions and threshold are optional.
    let parsed: Vec<CustomRuleSpec> = serde_json::from_str(
        r#"[{"rule":"a"},{"rule":"b","yes_description":"y","no_description":"n","threshold":0.4}]"#,
    )
    .expect("rule specs");
    assert_eq!(parsed, vec![CustomRuleSpec::plain("a"), spec("b", Some("y"), Some("n"), Some(0.4))]);
    assert_eq!(serde_json::to_string(&parsed[0]).unwrap(), r#"{"rule":"a"}"#);
}
