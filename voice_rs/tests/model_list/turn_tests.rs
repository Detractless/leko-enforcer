//! Real turns through the fake tool: a signed-out tool, a timeout, the spoken gate and the plain
//! reply when no on-device model is ready.

use std::sync::Arc;

use leko_voice::model_choice::model_list::{needs_model, none_ready, spoken_gate};
use leko_voice::replies::handle_voice_turn_cancellable;
use leko_voice::workers::{SttBackend, TtsBackend};
use serde_json::{json, Value};

use crate::harness::{Lab, UNSUPPORTED};
use crate::scripted_thread::{serial, site_rule, Thread};

const OFF: &str = "Turn off YouTube.";

struct NoStt;
impl SttBackend for NoStt {
    fn transcribe_primary(&self, _: &[f32]) -> Result<String, String> { Ok(String::new()) }
    fn is_loaded(&self) -> bool { false }
    fn unload(&self) {}
}

struct Said(Arc<std::sync::Mutex<Vec<String>>>);
impl TtsBackend for Said {
    fn speak(&self, text: &str) -> Result<(), String> {
        self.0.lock().unwrap().push(text.to_string());
        Ok(())
    }
    fn is_loaded(&self) -> bool { false }
    fn unload(&self) {}
}

/// A lab with `chosen` picked, the fake tool findable and `list` saved as the settings' list.
fn lab_with_list(chosen: &str, list: Option<Value>) -> Lab {
    let mut lab = Lab::new();
    std::env::set_var("LEKO_TEACHER_FAKE_CLI", &lab.fake);
    let mut cfg = json!({"theme": "dark", "chosenModel": chosen});
    if let Some(list) = list { cfg["modelList"] = list; }
    lab.put("pill-config.json", &cfg.to_string());
    lab.thread = Thread::with(vec![site_rule("yt", "Block YouTube", &["youtube.com"], true)]);
    lab
}

fn say(lab: &mut Lab, text: &str) -> String {
    let tts = Said(Arc::clone(&lab.thread.said));
    let config = lab.support.join("pill-config.json");
    handle_voice_turn_cancellable(&lab.router, &NoStt, &tts, &mut lab.thread.ctx, &[], text, &lab.thread.rules, &config, &lab.log, None)
        .unwrap().speech.unwrap_or_default()
}

fn list(device: &str, claude: &str) -> Value {
    json!([
        {"id": "instant", "name": "Instant", "group": "device", "state": device},
        {"id": "claude", "name": "Claude", "group": "tool", "state": claude},
        {"id": "gemini", "name": "Gemini", "group": "tool", "state": "connect"},
        {"id": "codex", "name": "Codex", "group": "tool", "state": "connect"},
    ])
}

fn config_of(lab: &Lab) -> Value {
    serde_json::from_str(&lab.file("pill-config.json")).unwrap()
}

pub fn a_signed_out_tool_goes_back_to_connect_and_a_timeout_does_not() {
    let _lock = serial();
    let mut lab = lab_with_list("claude", None);
    lab.slow();
    let said = say(&mut lab, OFF);
    assert!(said.starts_with("Claude took too long"), "{said:?}");
    let cfg = config_of(&lab);
    assert_eq!(cfg["chosenModel"], "claude", "a timeout leaves the tool picked");
    assert!(cfg.get("modelSignedOut").is_none(), "and ready");
    // Another failure leaves it ready too.
    let mut other = lab_with_list("claude", None);
    other.raw_out("not json at all");
    other.exit_code(1);
    say(&mut other, OFF);
    assert!(config_of(&other).get("modelSignedOut").is_none());
    // A signed out answer sends it back to connect and moves the pick.
    let mut out = lab_with_list("claude", None);
    out.raw_out(&json!({"result": "Not logged in. Please run /login"}).to_string());
    out.exit_code(1);
    say(&mut out, OFF);
    let cfg = config_of(&out);
    let claude = cfg["modelList"].as_array().unwrap().iter().find(|e| e["id"] == "claude").unwrap().clone();
    assert_eq!(claude["state"], "connect");
    assert_ne!(cfg["chosenModel"], "claude", "the pick moved to the first shown ready model");
    assert_eq!(cfg["modelSignedOut"], json!(["claude"]));
}

pub fn a_message_with_no_model_ready_opens_the_models_page_and_is_not_an_error() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("pill-config.json");
    let put = |cfg: Value| std::fs::write(&path, cfg.to_string()).unwrap();
    put(json!({"modelList": list("missing", "connect")}));
    let event = spoken_gate(&path).expect("one models_needed event");
    assert_eq!(event, leko_voice::ui_bridge::event_models_needed());
    assert_eq!(event["type"], "models_needed");
    assert!(event.get("state").is_none(), "it is not a state, so never the error look");
    // A ready model, a model that is only hidden, and an older file with no list.
    put(json!({"modelList": list("missing", "ready")}));
    assert!(spoken_gate(&path).is_none());
    put(json!({"modelList": list("missing", "ready"), "hiddenModels": ["claude"]}));
    assert!(spoken_gate(&path).is_some() && none_ready(&path));
    put(json!({"theme": "dark"}));
    assert!(spoken_gate(&path).is_none(), "an older file changes nothing");
    assert!(spoken_gate(&root.path().join("absent.json")).is_none());
}

pub fn a_turn_that_needs_an_on_device_model_gets_one_plain_reply_when_none_is_ready() {
    let _lock = serial();
    // The picked tool fails and the on-device model is missing: one plain reply, no lead line.
    let mut lab = lab_with_list("claude", Some(list("missing", "ready")));
    lab.raw_out("");
    lab.exit_code(1);
    assert_eq!(say(&mut lab, UNSUPPORTED), needs_model());
    assert_eq!(needs_model(), "That needs a local model. Open Models to get one.");
    assert!(!needs_model().contains("on this Mac"), "one name for one thing: the list says Local");
    // Instant picked with nothing behind it gets the same reply.
    let mut bare = lab_with_list("instant", Some(list("missing", "connect")));
    assert_eq!(say(&mut bare, UNSUPPORTED), needs_model());
    // With the on-device model ready the failing tool still hands over to Instant as before.
    let mut ready = lab_with_list("claude", Some(list("ready", "ready")));
    ready.raw_out("");
    ready.exit_code(1);
    let said = say(&mut ready, UNSUPPORTED);
    assert!(said.starts_with("Claude did not answer, so Instant answered."), "{said:?}");
}
