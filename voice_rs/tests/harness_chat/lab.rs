//! The Teacher's test lab with a fake tool that gives a different scripted reply to every ask and
//! keeps every request it was sent. An ask with no scripted reply gets nothing back.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::{Arc, Mutex};

use leko_core::models::Seal;
use leko_core::TechnologyManagementRule;
use leko_voice::dialog::actions::turn_clock::ScriptedClock;
use leko_voice::replies::handle_voice_turn_cancellable;
use leko_voice::workers::{SttBackend, TtsBackend};
use serde_json::{json, Value};

use crate::harness::Lab;
use crate::scripted_thread::{site_rule, start_now, Thread};

pub const CLAUDE_FAILED: &str = "Claude did not answer, so Instant answered.";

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

/// The fake tool: ask N is kept in `stdin.N` and answered with `reply.N`.
fn script(rec: &Path) -> String {
    let r = rec.display();
    format!(
        "#!/bin/sh\necho x >> \"{r}/calls\"\nn=$(($(wc -l < \"{r}/calls\")))\ncat > \"{r}/stdin.$n\"\n\
         [ -f \"{r}/slow.$n\" ] && sleep 20\ncat \"{r}/reply.$n\" 2>/dev/null\n\
         [ -f \"{r}/code\" ] && exit \"$(cat \"{r}/code\")\"\nexit 0\n"
    )
}

/// The rule every test starts with: "Block YouTube", on, with this seal.
pub fn youtube(seal: Seal) -> TechnologyManagementRule {
    let mut rule = site_rule("yt", "Block YouTube", &["youtube.com"], true);
    rule.seal = seal;
    rule
}

pub fn countdown() -> Seal {
    Seal::CountdownSeal { wait_seconds: 600, unseal_requested_at: None }
}

/// A reply in the agreed shape.
pub fn reply(say: &str, tools: Value) -> Value {
    json!({"say": say, "tools": tools})
}

pub struct ChatLab {
    pub lab: Lab,
    pub clock: Arc<ScriptedClock>,
}

impl ChatLab {
    /// A lab with these rules saved and the cloud model `claude` picked.
    pub fn with(rules: Vec<TechnologyManagementRule>) -> ChatLab {
        let mut lab = Lab::new();
        std::fs::write(&lab.fake, script(&lab.rec)).unwrap();
        std::fs::set_permissions(&lab.fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::env::set_var("LEKO_TEACHER_FAKE_CLI", &lab.fake);
        lab.toml("enabled = false");
        lab.thread = Thread::with(rules);
        let clock = Arc::new(ScriptedClock::new(start_now()));
        lab.thread.ctx.clock = clock.clone();
        let chat = ChatLab { lab, clock };
        chat.choose("claude");
        chat
    }

    /// The one rule "Block YouTube" with no seal.
    pub fn new() -> ChatLab {
        ChatLab::with(vec![youtube(Seal::NoSeal)])
    }

    pub fn choose(&self, model: &str) {
        self.lab.put("pill-config.json", &format!(r#"{{"theme":"dark","chosenModel":"{model}"}}"#));
    }

    /// The model's text for ask number `ask`, counted from 1 over the whole test.
    pub fn text_for(&self, ask: usize, text: &str) {
        self.raw_for(ask, &json!({"result": text}).to_string());
    }

    /// What the tool prints for ask number `ask`, as it is.
    pub fn raw_for(&self, ask: usize, out: &str) {
        std::fs::write(self.lab.rec.join(format!("reply.{ask}")), out).unwrap();
    }

    /// Scripts the replies to the next asks, in order.
    pub fn next(&self, replies: &[Value]) {
        let first = self.asks() + 1;
        for (i, value) in replies.iter().enumerate() {
            self.text_for(first + i, &value.to_string());
        }
    }

    /// Makes ask number `ask` hang past the time limit.
    pub fn slow(&self, ask: usize) {
        std::fs::write(self.lab.rec.join(format!("slow.{ask}")), "1").unwrap();
    }

    /// One real turn; the reply, or empty text.
    pub fn say(&mut self, text: &str) -> String {
        let lab = &mut self.lab;
        let tts = Said(Arc::clone(&lab.thread.said));
        let config = lab.support.join("pill-config.json");
        handle_voice_turn_cancellable(&lab.router, &NoStt, &tts, &mut lab.thread.ctx, &[], text, &lab.thread.rules, &config, &lab.log, None)
            .unwrap()
            .speech
            .unwrap_or_default()
    }

    /// Scripts one reply and says `text`.
    pub fn say_to(&mut self, text: &str, value: Value) -> String {
        self.next(&[value]);
        self.say(text)
    }

    /// The user's own yes to the draft or question a change opened: the app reads it, no model is asked.
    pub fn yes(&mut self) -> String {
        let asks = self.asks();
        let said = self.say("yes");
        assert_eq!(self.asks(), asks, "the yes started no tool");
        said
    }

    /// Scripts one reply, says `text` and gives the user's yes to what it opened; the reply to the yes.
    pub fn say_to_yes(&mut self, text: &str, value: Value) -> String {
        self.say_to(text, value);
        self.yes()
    }

    pub fn asks(&self) -> usize {
        self.lab.calls()
    }

    /// The whole text of ask number `ask`.
    pub fn prompt(&self, ask: usize) -> String {
        self.lab.recorded(&format!("stdin.{ask}"))
    }

    /// The JSON request inside ask number `ask`.
    pub fn request(&self, ask: usize) -> Value {
        let prompt = self.prompt(ask);
        let (_, request) = prompt.rsplit_once("Request:\n").expect("a request in the prompt");
        serde_json::from_str(request.trim()).expect("the request is JSON")
    }

    /// The rules file byte for byte.
    pub fn bytes(&self) -> Vec<u8> {
        std::fs::read(&self.lab.thread.rules).unwrap()
    }

    pub fn saved(&self) -> Vec<TechnologyManagementRule> {
        self.lab.thread.saved()
    }

    pub fn open_node(&self) -> Option<String> {
        self.lab.thread.open_node()
    }

    /// Writes the day file of `date` ("2026-12-10", the day of the scripted clock) with these apps
    /// (id, name, seconds) and sites (domain, seconds), next to the rules file.
    pub fn day(&self, date: &str, apps: &[(&str, &str, u64)], sites: &[(&str, u64)]) {
        use leko_core::services::usage_days::{days_dir, AppDay, DayFile, SiteDay};
        let file = DayFile {
            apps: apps.iter().map(|(id, name, seconds)| (id.to_string(), AppDay { name: name.to_string(), seconds: *seconds, opens: 1 })).collect(),
            sites: sites.iter().map(|(domain, seconds)| (domain.to_string(), SiteDay { seconds: *seconds, opens: 1 })).collect(),
        };
        let dir = days_dir(&self.lab.thread.rules);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{date}.json")), serde_json::to_vec(&file).unwrap()).unwrap();
    }

    pub fn last_row(&self) -> Value {
        self.lab.log_rows().last().cloned().expect("a decision log row")
    }
}
