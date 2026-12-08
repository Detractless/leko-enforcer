use std::collections::BTreeMap;

use crate::types::{ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult};

/// Abstracts raw GLiDE inference so tests and Pass K logic run headless without weights.
pub trait Scorer: Send + Sync {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError>;
    fn score_noul(&self, req: &NoulRequest) -> Result<NoulResult, DecisionError>;

    /// Scores independent questions, one answer per question in the same order, each with its own
    /// softmax. The default asks them one at a time; `GlideEngine` runs them as one batch.
    fn score_batch(&self, questions: &[BatchQuestion]) -> Result<Vec<BatchAnswer>, DecisionError> {
        questions.iter().map(|q| q.score_alone(self)).collect()
    }
}

/// One question of a `Scorer::score_batch` call.
#[derive(Debug, Clone)]
pub enum BatchQuestion {
    Noul(NoulRequest),
    Choice(ChoiceRequest),
}

/// The answer to one `BatchQuestion`.
#[derive(Debug, Clone)]
pub enum BatchAnswer {
    Noul(NoulResult),
    Choice(ChoiceResult),
}

impl BatchQuestion {
    /// Asks this question on its own through `score_noul` or `score_choice`.
    pub fn score_alone<S: Scorer + ?Sized>(&self, scorer: &S) -> Result<BatchAnswer, DecisionError> {
        Ok(match self {
            Self::Noul(req) => BatchAnswer::Noul(scorer.score_noul(req)?),
            Self::Choice(req) => BatchAnswer::Choice(scorer.score_choice(req)?),
        })
    }
}

/// Temperature-scaled softmax over `logits[..num_options]` in `f64`, matching Python GLiDE.
pub fn softmax_slice(logits: &[f32], num_options: usize, temperature: f64) -> Result<Vec<f64>, DecisionError> {
    if num_options == 0 {
        return Err(DecisionError::InvalidInput(
            "num_options must be at least 1".to_string(),
        ));
    }
    if logits.len() < num_options {
        return Err(DecisionError::Runtime(format!(
            "model returned {} logits, expected at least {num_options}",
            logits.len()
        )));
    }
    if !temperature.is_finite() || temperature <= 0.0 {
        return Err(DecisionError::InvalidInput(format!(
            "temperature must be positive finite, got {temperature}"
        )));
    }
    let mut scaled = Vec::with_capacity(num_options);
    let mut max_val = f64::NEG_INFINITY;
    for &raw in &logits[..num_options] {
        let val = f64::from(raw);
        if !val.is_finite() {
            return Err(DecisionError::Runtime(
                "model produced non-finite logit".to_string(),
            ));
        }
        let s = val / temperature;
        if s > max_val {
            max_val = s;
        }
        scaled.push(s);
    }
    let mut exps = Vec::with_capacity(num_options);
    let mut sum = 0.0_f64;
    for s in scaled {
        let e = (s - max_val).exp();
        sum += e;
        exps.push(e);
    }
    if sum <= 0.0 || !sum.is_finite() {
        return Err(DecisionError::Runtime(
            "softmax normalization overflowed".to_string(),
        ));
    }
    Ok(exps.into_iter().map(|e| e / sum).collect())
}

/// Convert raw model logits into a `ChoiceResult` with top-1 minus top-2 margin.
pub fn build_choice_result(
    keys: &[String],
    logits: &[f32],
    temperature: f64,
    latency_ms: f64,
) -> Result<ChoiceResult, DecisionError> {
    let probs = softmax_slice(logits, keys.len(), temperature)?;
    let mut best_idx = 0usize;
    let mut best_prob = f64::NEG_INFINITY;
    for (idx, &p) in probs.iter().enumerate() {
        if p > best_prob {
            best_prob = p;
            best_idx = idx;
        }
    }
    let mut sorted = probs.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let margin = if sorted.len() > 1 {
        sorted[sorted.len() - 1] - sorted[sorted.len() - 2]
    } else {
        sorted[0]
    };
    let mut map = BTreeMap::new();
    for (k, p) in keys.iter().zip(probs.into_iter()) {
        map.insert(k.clone(), p);
    }
    Ok(ChoiceResult {
        predicted: keys[best_idx].clone(),
        probabilities: map,
        margin,
        latency_ms,
    })
}

/// Convert raw model logits into a `NoulResult` matching `abs(p_true - 0.5) * 2`.
pub fn build_noul_result(
    logits: &[f32],
    temperature: f64,
    latency_ms: f64,
) -> Result<NoulResult, DecisionError> {
    let probs = softmax_slice(logits, 2, temperature)?;
    let p_true = probs[0];
    let confidence = (p_true - 0.5).abs() * 2.0;
    Ok(NoulResult {
        noul: p_true,
        confidence,
        latency_ms,
    })
}
