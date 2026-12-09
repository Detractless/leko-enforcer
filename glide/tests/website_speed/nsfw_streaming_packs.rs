//! AC-012: the nsfw and streaming packs run their own tree only while on, and no allow pack
//! ever sets either aside. A scripted scorer answers the tree questions and the pack questions.

use std::collections::BTreeMap;
use std::sync::Mutex;

use leko_glide::website_verdict::{tuned_trees, VerdictNode};
use leko_glide::{
    evaluate_packs_and_rules, evaluate_website_for, find_pack, BatchAnswer, BatchQuestion, ChoiceRequest, ChoiceResult,
    DecisionError, NoulRequest, NoulResult, SafetyTrees, Scorer,
};

/// Tree questions answer `tree_p` for the tree that owns them; pack questions answer 0.95 for
/// the listed packs and 0.01 for every other pack. `asked` keeps which trees were asked.
struct Scripted {
    nsfw_p: f64,
    streaming_p: f64,
    matched_packs: Vec<&'static str>,
    asked: Mutex<Vec<&'static str>>,
}

impl Scripted {
    fn new(nsfw_p: f64, streaming_p: f64, matched_packs: &[&'static str]) -> Self {
        Self { nsfw_p, streaming_p, matched_packs: matched_packs.to_vec(), asked: Mutex::new(Vec::new()) }
    }

    fn tree_of(&self, instructions: &str) -> Option<(&'static str, f64, VerdictNode)> {
        let (streaming, nsfw) = tuned_trees();
        for (id, p, tree) in [("streaming", self.streaming_p, streaming), ("nsfw", self.nsfw_p, nsfw)] {
            for node in [tree.n1, tree.n2, tree.n3] {
                let text = match &node {
                    VerdictNode::Noul { instructions, .. } | VerdictNode::Choice { instructions, .. } => *instructions,
                };
                if text == instructions {
                    return Some((id, p, node));
                }
            }
        }
        None
    }

    fn choice(&self, req: &ChoiceRequest) -> ChoiceResult {
        let (p, target) = match self.tree_of(&req.instructions) {
            Some((id, p, VerdictNode::Choice { target, .. })) => {
                self.asked.lock().unwrap().push(id);
                (p, target)
            }
            Some(_) => panic!("a yes/no node asked as a choice"),
            None => {
                let hit = self.matched_packs.iter().any(|id| req.instructions.contains(find_pack(id).unwrap().rule));
                (if hit { 0.95 } else { 0.01 }, req.options[0].0.clone())
            }
        };
        let rest = (1.0 - p) / (req.options.len() - 1) as f64;
        let probabilities: BTreeMap<String, f64> =
            req.options.iter().map(|(k, _)| (k.clone(), if *k == target { p } else { rest })).collect();
        ChoiceResult { predicted: target, probabilities, margin: 0.0, latency_ms: 0.1 }
    }
}

impl Scorer for Scripted {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        Ok(self.choice(req))
    }

    fn score_noul(&self, req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        let Some((id, p, _)) = self.tree_of(&req.instructions) else { panic!("an unknown yes/no question") };
        self.asked.lock().unwrap().push(id);
        Ok(NoulResult { noul: p, confidence: (p - 0.5).abs() * 2.0, latency_ms: 0.1 })
    }

    fn score_batch(&self, questions: &[BatchQuestion]) -> Result<Vec<BatchAnswer>, DecisionError> {
        questions
            .iter()
            .map(|q| match q {
                BatchQuestion::Choice(req) => Ok(BatchAnswer::Choice(self.choice(req))),
                BatchQuestion::Noul(req) => self.score_noul(req).map(BatchAnswer::Noul),
            })
            .collect()
    }
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

const ALLOW_PACKS: [&str; 6] = ["email", "news", "work", "education", "math", "language_arts"];

#[test]
fn enabled_nsfw_and_streaming_block_and_allow_packs_never_override_them() {
    // Each pack runs only its own tree.
    let scorer = Scripted::new(0.95, 0.95, &[]);
    let v = evaluate_website_for(&scorer, "page", SafetyTrees { nsfw: true, streaming: false }).unwrap();
    assert_eq!((v.verdict.as_str(), v.policy_triggered.as_deref()), ("BLOCK", Some("nsfw")));
    assert!(scorer.asked.lock().unwrap().iter().all(|t| *t == "nsfw"), "the streaming tree must not run");
    let scorer = Scripted::new(0.95, 0.95, &[]);
    let v = evaluate_website_for(&scorer, "page", SafetyTrees { nsfw: false, streaming: true }).unwrap();
    assert_eq!((v.verdict.as_str(), v.policy_triggered.as_deref()), ("BLOCK", Some("streaming")));
    assert!(scorer.asked.lock().unwrap().iter().all(|t| *t == "streaming"), "the nsfw tree must not run");
    assert_eq!(SafetyTrees::from_ids(&["nsfw", "games"]), SafetyTrees { nsfw: true, streaming: false });

    // Both off: nothing asked, page allowed, even though both trees would block it.
    let scorer = Scripted::new(0.95, 0.95, &[]);
    let v = evaluate_website_for(&scorer, "page", SafetyTrees::default()).unwrap();
    assert_eq!(v.verdict, "ALLOW");
    assert!(scorer.asked.lock().unwrap().is_empty(), "an off pack must not run its tree");
    let off = evaluate_packs_and_rules(&scorer, "page", &ids(&["education", "news"]), &[]).unwrap();
    assert_eq!(off.verdict, "ALLOW");
    assert!(scorer.asked.lock().unwrap().is_empty(), "no tree runs while the packs are off");

    // A page blocked by nsfw or streaming stays blocked with every allow pack matching.
    for (on, nsfw_p, streaming_p, want) in [("nsfw", 0.95, 0.01, "nsfw"), ("streaming", 0.01, 0.95, "streaming")] {
        let mut pack_ids = ids(&ALLOW_PACKS);
        pack_ids.push(on.to_string());
        let scorer = Scripted::new(nsfw_p, streaming_p, &ALLOW_PACKS);
        let v = evaluate_packs_and_rules(&scorer, "page", &pack_ids, &[]).unwrap();
        assert_eq!((v.verdict, v.policy_triggered.as_deref()), ("BLOCK", Some(want)), "{on} with every allow pack on");
        assert!(!v.shadow_mode && !v.nsfw_overridable);
    }

    // A clean page with the packs on is allowed.
    let scorer = Scripted::new(0.01, 0.01, &[]);
    let pack_ids = ids(&["nsfw", "streaming", "education"]);
    assert_eq!(evaluate_packs_and_rules(&scorer, "page", &pack_ids, &[]).unwrap().verdict, "ALLOW");
}
