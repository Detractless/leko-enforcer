//! A router that answers one chosen label, and a way to run one turn on a scripted thread.

use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use leko_glide::scoring::Scorer;
use leko_glide::{ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult};
use leko_voice::dialog::spec::{self, spec_wording::phrases};
use leko_voice::replies::{handle_voice_turn_with_paths, VoiceTurnResult};
use leko_voice::workers::{SttBackend, TtsBackend};

use crate::scripted_thread::{config_root, serial, KeywordRouter, Thread};

/// Picks `label` whenever it is offered; every other question goes to the keyword router.
pub struct LabelRouter {
    pub label: &'static str,
    pub inner: KeywordRouter,
}

impl LabelRouter {
    pub fn new(label: &'static str) -> LabelRouter {
        LabelRouter { label, inner: KeywordRouter::default() }
    }
}

impl Scorer for LabelRouter {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        // The scope question comes first: say "out of scope" so the split question is asked.
        let pick = ["out_of_scope_or_gibberish", self.label].into_iter().find(|want| req.options.iter().any(|(k, _)| k == want));
        let Some(pick) = pick else {
            return self.inner.score_choice(req);
        };
        let others = (req.options.len() - 1).max(1) as f64;
        let probabilities = req.options.iter().map(|(k, _)| (k.clone(), if k == pick { 0.9 } else { 0.1 / others })).collect();
        Ok(ChoiceResult { predicted: pick.to_string(), probabilities, margin: 0.8, latency_ms: 0.0 })
    }

    fn score_noul(&self, req: &NoulRequest) -> Result<NoulResult, DecisionError> {
        self.inner.score_noul(req)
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

/// One turn on `thread` through the real turn path, routed by `router`.
pub fn turn_with(thread: &mut Thread, router: &dyn Scorer, text: &str) -> VoiceTurnResult {
    let tts = Said(Arc::clone(&thread.said));
    let none = Path::new("");
    handle_voice_turn_with_paths(router, &NoStt, &tts, &mut thread.ctx, &[], text, &thread.rules, none, none).unwrap()
}

fn lines(key: &str) -> Vec<String> {
    spec::default_spec().lists.get(key).cloned().unwrap_or_else(|| panic!("{key} is a variety list"))
}

fn is_one_of(reply: &str, keys: &[&str]) -> bool {
    keys.iter().any(|key| lines(key).iter().any(|line| line == reply))
}

/// AC-007: the greeting and presence phrases are answered before the router, from the data file.
pub fn check_presence() {
    let _guard = serial();
    config_root();
    for phrase in ["Hello, is anyone there?", "Hey, are you there?", "good morning Maeve", "anyone there"] {
        let mut thread = Thread::open();
        let reply = thread.say(phrase);
        assert!(is_one_of(&reply, &["general.greeting", "general.presence"]), "{phrase:?} got {reply:?}");
        assert_eq!(thread.router.calls.load(Ordering::SeqCst), 0, "{phrase:?} must not reach the router");
    }
    // A command after hello still routes: the sentence is more than a greeting.
    let mut thread = Thread::open();
    let reply = thread.say("hello block YouTube");
    assert!(!is_one_of(&reply, &["general.greeting", "general.presence"]), "got {reply:?}");
    assert!(thread.router.calls.load(Ordering::SeqCst) > 0, "the router must see it");
    // The phrase lists come from the data file: a custom list answers, a broken file answers nothing.
    let custom = phrases::parse("greeting = [\"yo\"]\n");
    assert_eq!(phrases::canned_from(&custom, "Yo!").map(|c| c.0), Some("greeting"));
    assert!(phrases::canned_from(&custom, "hello").is_none());
    assert!(phrases::parse("greeting = [").is_empty());
    assert!(phrases::lists()["presence"].iter().any(|p| p == "anyone there"));
}

/// AC-008: after the router says unsupported, each kind of request gets its own honest reply.
pub fn check_unsupported() {
    let _guard = serial();
    config_root();
    for line in lines("general.unsupported") {
        assert!(!line.to_lowercase().contains("yet"), "{line:?}");
        assert!(line.contains("rules"), "{line:?} must name what Maeve does");
    }
    let cases = [
        ("google pasta recipes for me", "boundary.online"),
        ("open https://example.com for me", "boundary.online"),
        ("play music on my iPad", "boundary.device"),
        ("call my mom on my phone", "boundary.device"),
        ("turn off all my notifications", "boundary.notifications"),
        ("what is the capital of France", "general.unsupported"),
    ];
    for (text, key) in cases {
        let mut thread = Thread::open();
        let router = LabelRouter::new("unsupported_feature_request");
        let reply = turn_with(&mut thread, &router, text).speech.unwrap_or_default();
        assert!(lines(key).contains(&reply), "{text:?} got {reply:?}, wanted a {key} line");
        for other in ["boundary.online", "boundary.device", "boundary.notifications", "general.unsupported"] {
            assert!(other == key || !lines(other).contains(&reply), "{text:?} said a {other} line");
        }
    }
    // The check sits after the router: a rule about notifications is a rule, not a boundary.
    let mut thread = Thread::open();
    let reply = thread.say("block notifications from Slack while I work");
    let all = ["boundary.online", "boundary.device", "boundary.notifications", "general.unsupported"];
    assert!(!is_one_of(&reply, &all), "got {reply:?}");
    assert!(thread.router.calls.load(Ordering::SeqCst) > 0);
}
