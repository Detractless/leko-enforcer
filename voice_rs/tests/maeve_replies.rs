use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use leko_glide::scoring::Scorer;
use leko_glide::{ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult};
use leko_voice::replies::{
    handle_voice_turn, REPLY_ACK, REPLY_CANCEL, REPLY_GIBBERISH, REPLY_GREETING, REPLY_UNSUPPORTED,
};
use leko_voice::turn_context::TurnContext;
use leko_voice::workers::{SttBackend, TtsBackend};

struct MockScorer;
impl Scorer for MockScorer {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        let mut probs = BTreeMap::new();
        let pick = if req.state.contains("weather") && req.options.iter().any(|(k, _)| k == "out_of_scope_or_gibberish") {
            "out_of_scope_or_gibberish"
        } else if req.state.contains("weather") && req.options.iter().any(|(k, _)| k == "unsupported_feature_request") {
            "unsupported_feature_request"
        } else if req.state.contains("asdf") && req.options.iter().any(|(k, _)| k == "out_of_scope_or_gibberish") {
            "out_of_scope_or_gibberish"
        } else if req.state.contains("asdf") && req.options.iter().any(|(k, _)| k == "gibberish_or_aborted") {
            "gibberish_or_aborted"
        } else if req.options.iter().any(|(k, _)| k == "final_abort_or_keep_as_is") {
            "final_abort_or_keep_as_is"
        } else {
            req.options[0].0.as_str()
        };
        for (k, _) in &req.options {
            probs.insert(k.clone(), if k == pick { 0.90 } else { 0.10 / ((req.options.len() - 1).max(1) as f64) });
        }
        Ok(ChoiceResult {
            predicted: pick.to_string(),
            probabilities: probs,
            margin: 0.80,
            latency_ms: 0.5,
        })
    }
    fn score_noul(&self, _req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        Ok(NoulResult { noul: 0.1, confidence: 0.8, latency_ms: 0.5 })
    }
}

struct MockStt;
impl SttBackend for MockStt {
    fn transcribe_primary(&self, _: &[f32]) -> Result<String, String> { Ok("asdf".into()) }
    fn transcribe_parakeet_retry(&self, _: &[f32]) -> Result<String, String> { Ok("asdf".into()) }
    fn is_loaded(&self) -> bool { false }
    fn unload(&self) {}
}

struct MockTts(Arc<Mutex<Vec<String>>>);
impl TtsBackend for MockTts {
    fn speak(&self, text: &str) -> Result<(), String> {
        self.0.lock().unwrap().push(text.to_string());
        Ok(())
    }
    fn is_loaded(&self) -> bool { false }
    fn unload(&self) {}
}

#[test]
fn calm_maeve_non_action_replies_and_parakeet_retry_hold() {
    let spoken = Arc::new(Mutex::new(Vec::new()));
    let tts = MockTts(Arc::clone(&spoken));
    let mut ctx = TurnContext::default();

    let g = handle_voice_turn(&MockScorer, &MockStt, &tts, &mut ctx, &[], "hey maeve").unwrap();
    assert_eq!(g.speech.as_deref(), Some(REPLY_GREETING));

    let a = handle_voice_turn(&MockScorer, &MockStt, &tts, &mut ctx, &[], "thanks").unwrap();
    assert_eq!(a.speech.as_deref(), Some(REPLY_ACK));

    let u = handle_voice_turn(&MockScorer, &MockStt, &tts, &mut ctx, &[], "what's the weather").unwrap();
    assert_eq!(u.speech.as_deref(), Some(REPLY_UNSUPPORTED));

    let gib = handle_voice_turn(&MockScorer, &MockStt, &tts, &mut ctx, &[0.1; 1600], "asdf").unwrap();
    assert!(gib.parakeet_retried);
    assert_eq!(gib.speech.as_deref(), Some(REPLY_GIBBERISH));

    let c = handle_voice_turn(&MockScorer, &MockStt, &tts, &mut ctx, &[], "never mind").unwrap();
    assert_eq!(c.speech.as_deref(), Some(REPLY_CANCEL));

    let abort = handle_voice_turn(
        &MockScorer,
        &MockStt,
        &tts,
        &mut ctx,
        &[],
        "give me a pass wait no leave it blocked",
    )
    .unwrap();
    assert!(abort.speech.is_none());
}
