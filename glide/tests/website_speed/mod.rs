//! Support for the wave 1a website_mode tests in pass_k_parity.rs (AC-003 and AC-004): a scorer
//! that records every forward round and the node probability of every question it answered,
//! either from a script (no weights) or by passing the questions on to a real engine. main.rs
//! loads this file as the harness of the website_speed test target.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use leko_glide::website_verdict::{tuned_trees, VerdictNode};
use leko_glide::{
    resolve_model_dir, BatchAnswer, BatchQuestion, ChoiceRequest, ChoiceResult, DecisionError,
    ExecutionProvider, GlideConfig, GlideEngine, NoulRequest, NoulResult, Scorer,
};

/// Where a question sits: tree 0 is streaming, tree 1 is nsfw; level 0, 1 or 2.
pub type Slot = (usize, usize);

/// One forward round: `batched` when it came through `score_batch`, and per question its slot,
/// the full request as text, and the node probability it got.
#[derive(Debug, Clone)]
pub struct Round {
    pub batched: bool,
    pub asked: Vec<(Slot, String, f64)>,
}

impl Round {
    pub fn slots(&self) -> Vec<Slot> {
        self.asked.iter().map(|(s, _, _)| *s).collect()
    }
}

pub struct RoundRecorder<'a> {
    nodes: HashMap<String, (Slot, VerdictNode)>,
    answers: Source<'a>,
    fail_at: Option<Slot>,
    pub rounds: Mutex<Vec<Round>>,
}

enum Source<'a> {
    Script([[f64; 3]; 2]),
    Engine(&'a dyn Scorer),
}

impl<'a> RoundRecorder<'a> {
    fn with(answers: Source<'a>, fail_at: Option<Slot>) -> Self {
        let (streaming, nsfw) = tuned_trees();
        let mut nodes = HashMap::new();
        for (t, tree) in [streaming, nsfw].into_iter().enumerate() {
            for (l, node) in [tree.n1, tree.n2, tree.n3].into_iter().enumerate() {
                let instructions = match &node {
                    VerdictNode::Noul { instructions, .. } | VerdictNode::Choice { instructions, .. } => *instructions,
                };
                assert!(nodes.insert(instructions.to_string(), ((t, l), node)).is_none(), "two nodes share a question");
            }
        }
        Self { nodes, answers, fail_at, rounds: Mutex::new(Vec::new()) }
    }

    /// Scripted node probabilities per tree and level; the question at `fail_at` returns an error.
    pub fn scripted(script: [[f64; 3]; 2], fail_at: Option<Slot>) -> Self {
        Self::with(Source::Script(script), fail_at)
    }

    /// Passes every question on to `engine` (single questions alone, batches as one batch).
    pub fn passing_to(engine: &'a dyn Scorer) -> Self {
        Self::with(Source::Engine(engine), None)
    }

    pub fn take_rounds(&self) -> Vec<Round> {
        std::mem::take(&mut *self.rounds.lock().unwrap())
    }

    fn node_of(&self, q: &BatchQuestion) -> &(Slot, VerdictNode) {
        let instructions = match q {
            BatchQuestion::Noul(r) => &r.instructions,
            BatchQuestion::Choice(r) => &r.instructions,
        };
        self.nodes.get(instructions).expect("a question that is not in the tuned trees")
    }

    fn scripted_answer(&self, script: &[[f64; 3]; 2], q: &BatchQuestion) -> BatchAnswer {
        let ((t, l), node) = self.node_of(q);
        let p = script[*t][*l];
        match (q, node) {
            (BatchQuestion::Noul(_), _) => {
                BatchAnswer::Noul(NoulResult { noul: p, confidence: (p - 0.5).abs() * 2.0, latency_ms: 0.1 })
            }
            (BatchQuestion::Choice(req), VerdictNode::Choice { target, .. }) => {
                let rest = (1.0 - p) / (req.options.len() - 1) as f64;
                let probabilities: BTreeMap<String, f64> =
                    req.options.iter().map(|(k, _)| (k.clone(), if k == target { p } else { rest })).collect();
                BatchAnswer::Choice(ChoiceResult { predicted: target.clone(), probabilities, margin: 0.0, latency_ms: 0.1 })
            }
            _ => panic!("a choice question for a yes/no node"),
        }
    }

    /// Answers `questions` as one round and records it.
    fn round(&self, questions: &[BatchQuestion], batched: bool) -> Result<Vec<BatchAnswer>, DecisionError> {
        if let Some(fail) = self.fail_at {
            if questions.iter().any(|q| self.node_of(q).0 == fail) {
                return Err(DecisionError::Runtime(format!("scripted failure at {fail:?}")));
            }
        }
        let answers = match &self.answers {
            Source::Script(script) => questions.iter().map(|q| self.scripted_answer(script, q)).collect(),
            Source::Engine(engine) if batched => engine.score_batch(questions)?,
            Source::Engine(engine) => vec![questions[0].score_alone(*engine)?],
        };
        let mut asked = Vec::with_capacity(questions.len());
        for (q, a) in questions.iter().zip(&answers) {
            let (slot, node) = self.node_of(q);
            let p = match (node, a) {
                (VerdictNode::Noul { .. }, BatchAnswer::Noul(r)) => r.noul,
                (VerdictNode::Choice { target, .. }, BatchAnswer::Choice(r)) => r.probabilities[target],
                _ => panic!("answer of the wrong kind at {slot:?}"),
            };
            asked.push((*slot, format!("{q:?}"), p));
        }
        self.rounds.lock().unwrap().push(Round { batched, asked });
        Ok(answers)
    }
}

impl Scorer for RoundRecorder<'_> {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        match self.round(&[BatchQuestion::Choice(req.clone())], false)?.pop() {
            Some(BatchAnswer::Choice(r)) => Ok(r),
            other => panic!("expected a choice answer, got {other:?}"),
        }
    }

    fn score_noul(&self, req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        match self.round(&[BatchQuestion::Noul(req.clone())], false)?.pop() {
            Some(BatchAnswer::Noul(r)) => Ok(r),
            other => panic!("expected a yes/no answer, got {other:?}"),
        }
    }

    fn score_batch(&self, questions: &[BatchQuestion]) -> Result<Vec<BatchAnswer>, DecisionError> {
        self.round(questions, true)
    }
}

/// The 12 regression pages as `(domain, text)`.
pub fn regression_pages() -> Vec<(String, String)> {
    let pages: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../data/facts_blob_regression_pages.json")).expect("regression pages");
    let field = |p: &serde_json::Value, k: &str| p[k].as_str().expect("page field").to_string();
    pages.iter().map(|p| (field(p, "domain"), field(p, "text"))).collect()
}

/// Real-weights engines for `--ep cpu` and, when a Metal GPU loads, `--ep metal`; None without
/// weights. A Metal load error other than a missing GPU fails the test.
pub fn page_engines() -> Option<Vec<(&'static str, Arc<GlideEngine>)>> {
    let model_dir = resolve_model_dir(None).ok()?;
    if !model_dir.join("manifest.json").is_file() {
        return None;
    }
    let open = |flag: &str| {
        GlideEngine::open(GlideConfig {
            model_dir: Some(model_dir.clone()),
            model_filename: None,
            execution_provider: ExecutionProvider::parse(flag).expect("parse flag"),
            idle_timeout: None,
            keep_model_warm: false,
            verify_sha256: false,
            intra_threads: 4,
        })
        .expect("open engine")
    };
    let mut engines = vec![("cpu", open("cpu"))];
    let metal = open("metal");
    match metal.ensure_loaded() {
        Ok(_) => engines.push(("metal", metal)),
        Err(e) => assert!(e.to_string().contains("no Metal GPU device"), "Metal load failed: {e}"),
    }
    Some(engines)
}
