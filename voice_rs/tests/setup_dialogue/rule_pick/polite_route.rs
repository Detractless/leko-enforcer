//! A command asked politely ("Can you block YouTube for an hour?") that the router takes for a
//! question about what is possible gets one more route without its opener.

use std::path::Path;
use std::sync::Arc;

use leko_glide::scoring::Scorer;
use leko_glide::{ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult};
use leko_voice::dialog::spec;
use leko_voice::replies::{handle_voice_turn_with_paths, VoiceTurnResult};

use crate::{KeywordRouter, Thread};

/// Reads every sentence that opens with "can" or "could" as a question about what is possible,
/// the way the real model did; everything else goes to the keyword router.
#[derive(Default)]
struct PoliteBlind {
    inner: KeywordRouter,
}

impl Scorer for PoliteBlind {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        let text = req.state.rsplit("Latest words: ").next().unwrap_or(&req.state).to_lowercase();
        let polite = text.trim_start().starts_with("can ") || text.trim_start().starts_with("could ");
        let pick = ["conversation_or_help", "ask_capability"].into_iter().find(|key| polite && req.options.iter().any(|(k, _)| k == key));
        let Some(pick) = pick else { return self.inner.score_choice(req) };
        self.inner.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let probabilities = req.options.iter().map(|(key, _)| (key.clone(), if key == pick { 0.9 } else { 0.01 })).collect();
        Ok(ChoiceResult { predicted: pick.to_string(), probabilities, margin: 0.8, latency_ms: 0.0 })
    }

    fn score_noul(&self, req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        self.inner.score_noul(req)
    }
}

fn turn(thread: &mut Thread, router: &PoliteBlind, text: &str) -> VoiceTurnResult {
    let tts = crate::Said(Arc::clone(&thread.said));
    let none = Path::new("");
    handle_voice_turn_with_paths(router, &crate::NoStt, &tts, &mut thread.ctx, &[], text, &thread.rules, none, none).unwrap()
}

#[test]
fn a_polite_command_that_names_a_site_is_routed_again_as_a_change() {
    let (router, mut thread) = (PoliteBlind::default(), Thread::open());
    let result = turn(&mut thread, &router, "Can you block YouTube for an hour?");
    assert_eq!(result.predicted, "change_state");
    let reply = result.speech.unwrap_or_default();
    assert_ne!(reply, spec::say("general.capability", &[]), "it is not answered as a question");
    assert!(thread.ctx.dialog.frame.draft.is_some(), "a YouTube rule is being made: {reply}");
}

#[test]
fn a_real_question_about_what_is_possible_keeps_its_answer_and_costs_no_second_route() {
    let (router, mut thread) = (PoliteBlind::default(), Thread::open());
    let result = turn(&mut thread, &router, "Can you block apps?");
    assert_eq!(result.speech.unwrap_or_default(), spec::say("general.capability", &[]));
    let first = router.inner.calls.load(std::sync::atomic::Ordering::SeqCst);

    let (plain, mut other) = (PoliteBlind::default(), Thread::open());
    turn(&mut other, &plain, "Can you do that sort of thing?");
    assert_eq!(first, plain.inner.calls.load(std::sync::atomic::Ordering::SeqCst), "no extra router call without a named target");
}
