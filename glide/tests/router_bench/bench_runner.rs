//! Runs one case through the router with a scorer that records every model call, then scores
//! the result against the case and works out how far each stage led its runner-up.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Instant;

use leko_glide::pass_k::prompts::{CAPABILITY_QUESTION, LITERAL_GUARD_QUESTION, SCOPE_QUESTION, SPLIT_QUESTION, TIER1_QUESTION};
use leko_glide::types::{ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult};
use leko_glide::Scorer;

use crate::case_file::{Case, Frame};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// The router as it was at 30292d7: an open frame is fed as the raw chat log.
    Baseline,
    /// The router on this branch: an open frame goes to Stage 0 as a short summary.
    Final,
}

#[derive(Clone, Debug)]
pub struct Call {
    pub stage: String,
    pub predicted: String,
    pub lead: f64,
    pub probabilities: BTreeMap<String, f64>,
}

#[derive(Clone, Debug)]
pub struct Run {
    pub outcome: serde_json::Value,
    pub calls: Vec<Call>,
    pub ms: f64,
}

struct Recorder<'a> {
    inner: &'a dyn Scorer,
    calls: Mutex<Vec<Call>>,
}

/// The stage a request belongs to, read from its question and option labels.
fn stage_of(req: &ChoiceRequest) -> String {
    let has = |l: &str| req.options.iter().any(|(k, _)| k == l);
    let q = req.instructions.as_str();
    let s = if has("new_topic") {
        "stage0"
    } else if q == SCOPE_QUESTION {
        "scope"
    } else if q == SPLIT_QUESTION {
        "split"
    } else if q == TIER1_QUESTION {
        "tier1"
    } else if has("create_rule") {
        "tier2:change_state"
    } else if has("list_rules") {
        "tier2:inspect_state"
    } else if has("explain_term") {
        "tier2:conversation_or_help"
    } else if q == CAPABILITY_QUESTION {
        "capability"
    } else if q == LITERAL_GUARD_QUESTION {
        "literal_guard"
    } else {
        "other"
    };
    s.to_string()
}

impl Scorer for Recorder<'_> {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        let res = self.inner.score_choice(req)?;
        let call = Call { stage: stage_of(req), predicted: res.predicted.clone(), lead: res.margin, probabilities: res.probabilities.clone() };
        self.calls.lock().expect("calls").push(call);
        Ok(res)
    }
    fn score_noul(&self, req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        self.inner.score_noul(req)
    }
}

/// The state `voice_rs/src/dialog/history.rs` `state_for` built at 30292d7, byte for byte.
pub fn history_state(frame: &Frame, text: &str) -> String {
    let cut = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect::<String>();
    let mut state = String::from("Earlier in this conversation:\n");
    for [user, maeve] in &frame.history {
        state.push_str(&format!("User: {}\n", cut(user)));
        if !maeve.is_empty() {
            state.push_str(&format!("Maeve: {}\n", cut(maeve)));
        }
    }
    state.push_str(&format!("\nLatest user message: {text}"));
    state
}

/// Routes one phrase, with an optional open frame, and records every call.
pub fn run(scorer: &dyn Scorer, text: &str, frame: Option<&Frame>, mode: Mode) -> Run {
    let rec = Recorder { inner: scorer, calls: Mutex::new(Vec::new()) };
    let start = Instant::now();
    let outcome = match mode {
        Mode::Baseline => {
            let state = frame.map_or_else(|| text.to_string(), |f| history_state(f, text));
            leko_glide::route_turn_with_state(&rec, &state, text, "tier1_outcome", "")
        }
        Mode::Final => crate::model_run::route_final(&rec, text, frame),
    }
    .unwrap_or_else(|e| panic!("route {text:?}: {e}"));
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    let calls = rec.calls.into_inner().expect("calls");
    Run { outcome: serde_json::to_value(outcome).expect("outcome to json"), calls, ms }
}

pub struct Verdict {
    pub ok: bool,
    pub got_final: String,
    pub got_sub: String,
    pub got_stage0: String,
}

fn field(v: &serde_json::Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_string()
}

/// The sub label: the outcome's own field on this branch, or rebuilt from the recorded Tier 2
/// probe of the final branch for the baseline, whose outcome had no such field.
pub fn sub_label(run: &Run, mode: Mode) -> String {
    let predicted = field(&run.outcome, "predicted");
    match mode {
        Mode::Final => field(&run.outcome, "sub_label"),
        Mode::Baseline => run
            .calls
            .iter()
            .rev()
            .find(|c| c.stage == format!("tier2:{predicted}") && c.predicted != "none_of_these")
            .map(|c| c.predicted.clone())
            .unwrap_or_default(),
    }
}

pub fn judge(case: &Case, run: &Run, mode: Mode) -> Verdict {
    let got_final = field(&run.outcome, "predicted");
    let got_sub = sub_label(run, mode);
    let got_stage0 = field(&run.outcome, "stage0");
    let final_ok = match case.final_label.as_str() {
        "no_change" => got_final != "change_state" && got_final != "follow_up",
        "follow_up" if mode == Mode::Baseline => got_final == "change_state",
        want => got_final == want,
    };
    let sub_ok = case.sub.as_deref().is_none_or(|s| got_sub == s);
    let stage0_ok = mode == Mode::Baseline || case.stage0.as_deref().unwrap_or("") == got_stage0;
    Verdict { ok: final_ok && sub_ok && stage0_ok, got_final, got_sub, got_stage0 }
}

/// The calls on the winning path (every call except Tier 2 probes of a branch that lost) and
/// the final deciding call (the last of those).
pub fn winning_path(run: &Run) -> Vec<Call> {
    let predicted = field(&run.outcome, "predicted");
    let branch = if predicted == "follow_up" { String::new() } else { format!("tier2:{predicted}") };
    run.calls.iter().filter(|c| !c.stage.starts_with("tier2:") || c.stage == branch).cloned().collect()
}

/// One line per stage, for the failure output.
pub fn trace(run: &Run) -> String {
    run.calls
        .iter()
        .map(|c| {
            let mut p: Vec<(&String, &f64)> = c.probabilities.iter().collect();
            p.sort_by(|a, b| b.1.total_cmp(a.1));
            let top: Vec<String> = p.iter().take(3).map(|(k, v)| format!("{k}={v:.3}")).collect();
            format!("{}->{} lead {:.3} [{}]", c.stage, c.predicted, c.lead, top.join(" "))
        })
        .collect::<Vec<_>>()
        .join("; ")
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Tally {
    pub right: usize,
    pub total: usize,
}

impl Tally {
    pub fn add(&mut self, ok: bool) {
        self.total += 1;
        self.right += usize::from(ok);
    }
    pub fn share(&self) -> f64 {
        if self.total == 0 { 1.0 } else { self.right as f64 / self.total as f64 }
    }
}

pub struct Score {
    pub overall: Tally,
    pub holdout: Tally,
    pub slices: BTreeMap<String, Tally>,
    pub misses: Vec<String>,
    pub per_case: BTreeMap<String, (bool, String, String)>,
    pub times: Vec<f64>,
    pub runs: BTreeMap<String, Run>,
}

/// Runs every case and scores it; prints the total and median time as plain information.
pub fn score_all(scorer: &dyn Scorer, cases: &[Case], mode: Mode) -> Score {
    let mut s = Score { overall: Tally::default(), holdout: Tally::default(), slices: BTreeMap::new(), misses: Vec::new(), per_case: BTreeMap::new(), times: Vec::new(), runs: BTreeMap::new() };
    for case in cases {
        let r = run(scorer, &case.text, case.frame.as_ref(), mode);
        let v = judge(case, &r, mode);
        s.overall.add(v.ok);
        if case.set == "holdout" {
            s.holdout.add(v.ok);
        }
        s.slices.entry(case.slice.clone()).or_default().add(v.ok);
        if !v.ok {
            let want = format!("{}/{}/{}", case.final_label, case.sub.as_deref().unwrap_or("-"), case.stage0.as_deref().unwrap_or("-"));
            let got = format!("{}/{}/{}", v.got_final, v.got_sub, v.got_stage0);
            s.misses.push(format!("MISS {} {:?} want {want} got {got} | {}", case.id, case.text, trace(&r)));
        }
        s.per_case.insert(case.id.clone(), (v.ok, v.got_final, v.got_sub));
        s.times.push(r.ms);
        s.runs.insert(case.id.clone(), r);
    }
    let mut t = s.times.clone();
    t.sort_by(f64::total_cmp);
    let median = t.get(t.len() / 2).copied().unwrap_or(0.0);
    println!("ROUTER BENCH TIME ({mode:?}, information only): total {:.1} s, median {median:.0} ms per case over {} cases", t.iter().sum::<f64>() / 1000.0, t.len());
    s
}
