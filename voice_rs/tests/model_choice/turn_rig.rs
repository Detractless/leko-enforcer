//! The setup of the picked-model turn tests: a lab with one rule, one real turn through the real
//! turn path, and the two reply shapes a fake tool can send.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use leko_core::models::Seal;
use leko_glide::DecisionError;
use leko_voice::replies::{handle_voice_turn_cancellable, VoiceTurnResult};
use leko_voice::workers::{SttBackend, TtsBackend};
use serde_json::{json, Value};

use crate::harness::Lab;
use crate::scripted_thread::{site_rule, Thread};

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

struct Said(Arc<std::sync::Mutex<Vec<String>>>);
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

pub fn config_with(lab: &Lab, chosen: &str) {
    lab.put("pill-config.json", &format!(r#"{{"theme":"dark","chosenModel":"{chosen}"}}"#));
}

/// A lab whose bar has `chosen` picked, the rule "Block YouTube" on, and the fake tool findable.
pub fn lab_with(chosen: &str, seal: Seal) -> Lab {
    let mut lab = Lab::new();
    std::env::set_var("LEKO_TEACHER_FAKE_CLI", &lab.fake);
    config_with(&lab, chosen);
    let mut rule = site_rule("yt", "Block YouTube", &["youtube.com"], true);
    rule.seal = seal;
    lab.thread = Thread::with(vec![rule]);
    lab
}

pub fn lab(chosen: &str) -> Lab {
    lab_with(chosen, Seal::NoSeal)
}

pub fn go(lab: &mut Lab, text: &str, cancel: Option<&AtomicBool>) -> Result<VoiceTurnResult, DecisionError> {
    let tts = Said(Arc::clone(&lab.thread.said));
    let config = lab.support.join("pill-config.json");
    handle_voice_turn_cancellable(&lab.router, &NoStt, &tts, &mut lab.thread.ctx, &[], text, &lab.thread.rules, &config, &lab.log, cancel)
}

pub fn say(lab: &mut Lab, text: &str) -> String {
    go(lab, text, None).unwrap().speech.unwrap_or_default()
}

/// A reply that asks the app to turn the rule off.
pub fn turn_off() -> Value {
    json!({"say": "", "tools": [{"tool": "turn_rule", "rule": "yt", "on": false}]})
}

/// The answer shape of the Teacher, which the harness does not take.
pub fn pick(label: &str, sentence: &str, confidence: f64) -> Value {
    json!({"kind": "route", "label": label, "sub_label": "", "sentence": sentence, "confidence": confidence})
}
