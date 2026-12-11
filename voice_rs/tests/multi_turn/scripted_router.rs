//! A scripted router and a thread driver for the multi turn tests. The router is in scope only
//! when the prompt state mentions blocking, so a follow up is understood only when the earlier
//! turns reach it. Every prompt it sees is recorded.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use leko_glide::scoring::Scorer;
use leko_glide::{ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult};
use leko_voice::replies::{handle_voice_turn_with_paths, VoiceTurnResult};
use leko_voice::turn_context::TurnContext;
use leko_voice::workers::{SttBackend, TtsBackend};

#[derive(Default)]
pub struct ScriptedRouter {
    pub seen: Mutex<Vec<ChoiceRequest>>,
}

impl Scorer for ScriptedRouter {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        self.seen.lock().unwrap().push(req.clone());
        let has = |key: &str| req.options.iter().any(|(k, _)| k == key);
        let in_scope = req.state.to_lowercase().contains("block");
        let pick = if has("out_of_scope_or_gibberish") {
            if in_scope { "in_scope_blocker_or_habits" } else { "out_of_scope_or_gibberish" }
        } else if has("unsupported_feature_request") {
            "unsupported_feature_request"
        } else if has("change_state") {
            "change_state"
        } else {
            req.options[0].0.as_str()
        };
        let mut probabilities = BTreeMap::new();
        for (key, _) in &req.options {
            probabilities.insert(key.clone(), if key == pick { 0.90 } else { 0.10 / ((req.options.len() - 1).max(1) as f64) });
        }
        Ok(ChoiceResult { predicted: pick.to_string(), probabilities, margin: 0.80, latency_ms: 0.0 })
    }

    fn score_noul(&self, _req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        Ok(NoulResult { noul: 0.1, confidence: 0.8, latency_ms: 0.0 })
    }
}

struct NoStt;
impl SttBackend for NoStt {
    fn transcribe_primary(&self, _: &[f32]) -> Result<String, String> {
        Ok(String::new())
    }
    fn is_loaded(&self) -> bool {
        false
    }
    fn unload(&self) {}
}

struct Said(Arc<Mutex<Vec<String>>>);
impl TtsBackend for Said {
    fn speak(&self, text: &str) -> Result<(), String> {
        self.0.lock().unwrap().push(text.to_string());
        Ok(())
    }
    fn is_loaded(&self) -> bool {
        false
    }
    fn unload(&self) {}
}

/// One open pill thread: the context carried from turn to turn, a rules file in a temp folder
/// and everything Maeve said.
pub struct Thread {
    pub ctx: TurnContext,
    pub router: ScriptedRouter,
    pub said: Arc<Mutex<Vec<String>>>,
    pub rules: PathBuf,
    _dir: tempfile::TempDir,
}

impl Thread {
    pub fn open() -> Thread {
        let dir = tempfile::tempdir().unwrap();
        let rules = dir.path().join("rules.json");
        Thread { ctx: TurnContext::default(), router: ScriptedRouter::default(), said: Arc::default(), rules, _dir: dir }
    }

    pub fn turn(&mut self, text: &str) -> VoiceTurnResult {
        let tts = Said(Arc::clone(&self.said));
        let none = Path::new("");
        let result = handle_voice_turn_with_paths(&self.router, &NoStt, &tts, &mut self.ctx, &[], text, &self.rules, none, none);
        result.unwrap()
    }

    /// One turn routed by another scorer, with the same context, rules file and voice.
    pub fn turn_with(&mut self, router: &dyn Scorer, text: &str) -> VoiceTurnResult {
        let tts = Said(Arc::clone(&self.said));
        let none = Path::new("");
        handle_voice_turn_with_paths(router, &NoStt, &tts, &mut self.ctx, &[], text, &self.rules, none, none).unwrap()
    }

    pub fn say(&mut self, text: &str) -> String {
        self.turn(text).speech.unwrap_or_default()
    }

    pub fn draft(&self) -> leko_voice::dialog::BlockDraft {
        self.ctx.dialog.frame.draft.clone().expect("a block draft is open")
    }
}
