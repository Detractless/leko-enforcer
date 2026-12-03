use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use leko_glide::scoring::Scorer;
use leko_glide::{ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult};
use leko_voice::replies::handle_voice_turn_cancellable;
use leko_voice::turn_context::TurnContext;
use leko_voice::workers::{SttBackend, TtsBackend};

struct MockScorer {
    cancel_on_score: Option<Arc<AtomicBool>>,
}

impl Scorer for MockScorer {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        if let Some(flag) = &self.cancel_on_score {
            flag.store(true, Ordering::SeqCst);
        }
        let mut probabilities = BTreeMap::new();
        for (key, _) in &req.options {
            probabilities.insert(key.clone(), 0.1 / (req.options.len().max(1) as f64));
        }
        Ok(ChoiceResult {
            predicted: "final_abort_or_keep_as_is".to_string(),
            probabilities,
            margin: 0.9,
            latency_ms: 0.5,
        })
    }
    fn score_noul(&self, _req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        Ok(NoulResult { noul: 0.0, confidence: 1.0, latency_ms: 0.5 })
    }
}

struct CountingStt(Arc<Mutex<usize>>);
impl SttBackend for CountingStt {
    fn transcribe_primary(&self, _: &[f32]) -> Result<String, String> {
        *self.0.lock().unwrap() += 1;
        Ok(String::new())
    }
    fn transcribe_parakeet_retry(&self, _: &[f32]) -> Result<String, String> {
        *self.0.lock().unwrap() += 1;
        Ok(String::new())
    }
    fn is_loaded(&self) -> bool { false }
    fn unload(&self) {}
}

struct CountingTts(Arc<Mutex<usize>>);
impl TtsBackend for CountingTts {
    fn speak(&self, _text: &str) -> Result<(), String> {
        *self.0.lock().unwrap() += 1;
        Ok(())
    }
    fn is_loaded(&self) -> bool { false }
    fn unload(&self) {}
}

#[test]
fn pre_cancelled_turn_does_no_work() {
    let stt_calls = Arc::new(Mutex::new(0));
    let tts_calls = Arc::new(Mutex::new(0));
    let cancel = AtomicBool::new(true);
    let mut ctx = TurnContext::default();
    let result = handle_voice_turn_cancellable(
        &MockScorer { cancel_on_score: None },
        &CountingStt(Arc::clone(&stt_calls)),
        &CountingTts(Arc::clone(&tts_calls)),
        &mut ctx,
        &[],
        "change to dark mode",
        Path::new(""),
        Path::new(""),
        Path::new(""),
        Some(&cancel),
    );
    assert!(result.is_err());
    assert_eq!(*stt_calls.lock().unwrap(), 0);
    assert_eq!(*tts_calls.lock().unwrap(), 0);
    assert_eq!(ctx.active_draft, None);
}

#[test]
fn cancel_during_routing_prevents_speech() {
    let cancel = Arc::new(AtomicBool::new(false));
    let stt_calls = Arc::new(Mutex::new(0));
    let tts_calls = Arc::new(Mutex::new(0));
    let mut ctx = TurnContext::default();
    let result = handle_voice_turn_cancellable(
        &MockScorer { cancel_on_score: Some(Arc::clone(&cancel)) },
        &CountingStt(Arc::clone(&stt_calls)),
        &CountingTts(Arc::clone(&tts_calls)),
        &mut ctx,
        &[],
        "hello there",
        Path::new(""),
        Path::new(""),
        Path::new(""),
        Some(&cancel),
    );
    assert!(result.is_err());
    assert!(cancel.load(Ordering::SeqCst));
    assert_eq!(*tts_calls.lock().unwrap(), 0);
}
