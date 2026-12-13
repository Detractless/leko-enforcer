use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use leko_glide::scoring::Scorer;
use leko_glide::{ChoiceRequest, ChoiceResult, DecisionError, NoulRequest, NoulResult};
use leko_voice::replies::{
    handle_voice_turn,
};
use leko_voice::dialog::spec;
use leko_voice::turn_context::TurnContext;
use leko_voice::workers::{SttBackend, TtsBackend};

struct MockScorer;
impl Scorer for MockScorer {
    fn score_choice(&self, req: &ChoiceRequest) -> Result<ChoiceResult, DecisionError> {
        let mut probs = BTreeMap::new();
        // Follow up turns carry earlier turns as state; this mock judges the latest message only.
        let latest = req.state.rsplit("Latest user message: ").next().unwrap_or(&req.state);
        let pick = if latest.contains("weather") && req.options.iter().any(|(k, _)| k == "out_of_scope_or_gibberish") {
            "out_of_scope_or_gibberish"
        } else if latest.contains("weather") && req.options.iter().any(|(k, _)| k == "unsupported_feature_request") {
            "unsupported_feature_request"
        } else if latest.contains("asdf") && req.options.iter().any(|(k, _)| k == "out_of_scope_or_gibberish") {
            "out_of_scope_or_gibberish"
        } else if latest.contains("asdf") && req.options.iter().any(|(k, _)| k == "gibberish_or_aborted") {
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
fn calm_maeve_non_action_replies_hold() {
    let spoken = Arc::new(Mutex::new(Vec::new()));
    let tts = MockTts(Arc::clone(&spoken));
    let mut ctx = TurnContext::default();

    let g = handle_voice_turn(&MockScorer, &MockStt, &tts, &mut ctx, &[], "hey maeve").unwrap();
    assert!(spec::default_spec().lists["general.greeting"].contains(g.speech.as_ref().unwrap()));

    let a = handle_voice_turn(&MockScorer, &MockStt, &tts, &mut ctx, &[], "thanks").unwrap();
    assert!(spec::default_spec().lists["general.ack"].contains(a.speech.as_ref().unwrap()));

    let u = handle_voice_turn(&MockScorer, &MockStt, &tts, &mut ctx, &[], "what's the weather").unwrap();
    assert!(spec::default_spec().lists["general.unsupported"].contains(u.speech.as_ref().unwrap()));

    let gib = handle_voice_turn(&MockScorer, &MockStt, &tts, &mut ctx, &[0.1; 1600], "asdf").unwrap();
    assert!(spec::default_spec().lists["general.gibberish"].contains(gib.speech.as_ref().unwrap()));

    let c = handle_voice_turn(&MockScorer, &MockStt, &tts, &mut ctx, &[], "never mind").unwrap();
    assert!(spec::default_spec().lists["general.cancel"].contains(c.speech.as_ref().unwrap()));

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

/// Every website rule and pack reply: at most 2 sentences and 25 words, no em or en dash, and
/// no snake_case id.
#[test]
fn website_rule_and_pack_replies_are_short_plain_and_dash_free() {
    use leko_core::models::{Seal, Target};
    use leko_core::TechnologyManagementRule;
    use std::path::Path;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rules.json");
    let mut sealed = leko_core::domain::pack_rule("manga_comics", "manga and comics", "2026-01-01T00:00:00Z");
    sealed.seal = Seal::CountdownSeal { wait_seconds: 3600, unseal_requested_at: None };
    let mut topic = sealed.clone();
    topic.id = "long-topic".into();
    topic.name = "long topic".into();
    topic.target = Target::CustomWebsiteRule {
        text: "very long winded topic about many different celebrity rumours and gossip pages".into(),
        yes_description: None,
        no_description: None,
    };
    let rules: Vec<TechnologyManagementRule> = vec![sealed, topic];
    leko_core::store::atomic::save(&path, &leko_core::store::native_json::NativeStore { version: 1, rules }).unwrap();

    let mut replies = vec![
        spec::say("custom.ask_topic", &[]),
        spec::say("packs.unknown", &[]),
    ];
    let phrases = [
        "block websites about sports streaming",
        "block websites about sports streaming",
        "add a custom website rule to block a very long topic with many many words in it today",
        "block food delivery",
        "block food delivery",
        "turn off the food delivery pack",
        "remove the food delivery pack",
        "turn off the food delivery pack",
        "remove the food delivery pack",
        "block ai chatbots",
        "allow work sites",
        "block email sites",
        "block gaming and gambling and coding",
        "remove the manga pack",
        "allow manga and comics sites",
        "turn off the very long winded topic rule",
        "remove the custom rule about knitting",
        "block websites about",
        "allow streaming",
        "what policy packs are on",
        "list my custom rules",
    ];
    for text in phrases {
        let reply = leko_voice::turn_context::execute_core_command("change_state", text, &path, Path::new(""));
        replies.push(reply.unwrap_or_else(|| panic!("no reply to {text:?}")));
    }
    for name in ["games", "gambling", "music", "shopping", "coding", "social_media", "news", "math", "language_arts", "education"] {
        let spoken = leko_core::models::policy_pack(name).unwrap().spoken;
        let text = format!("enable the {spoken} pack");
        replies.push(leko_voice::turn_context::execute_core_command("change_state", &text, &path, Path::new("")).unwrap());
    }
    for text in ["what policy packs are on", "list my custom rules"] {
        replies.push(leko_voice::turn_context::execute_core_command("inspect_state", text, &path, Path::new("")).unwrap());
    }
    for reply in &replies {
        let words = reply.split_whitespace().count();
        let chars: Vec<char> = reply.chars().collect();
        let sentences = chars
            .iter()
            .enumerate()
            .filter(|(i, c)| matches!(c, '.' | '?' | '!') && chars.get(i + 1).map_or(true, |n| n.is_whitespace()))
            .count();
        assert!(words <= 25 && sentences <= 2, "too long ({words} words, {sentences} sentences): {reply}");
        assert!(!reply.contains('\u{2014}') && !reply.contains('\u{2013}'), "dash in: {reply}");
        assert!(!reply.contains('_'), "snake_case id in: {reply}");
    }
    assert!(replies.iter().any(|reply| reply.contains(" more.")), "{replies:?}");
}
