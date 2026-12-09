//! CLI proof flows: every unlock runs on an injected clock with scripted answers, so no test
//! reads the real stdin, the real clock or the live rules file.

mod pass_request;
mod pomodoro;
mod restart_seal;
mod unseal_and_prove;

use std::cell::RefCell;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use leko_cli::commands::proofs::proof_input::AnswerSource;
use leko_cli::commands::proofs::{stepping_clock, ProofEnv};
use leko_core::services::RecordingSleeper;
use leko_core::models::{Pass, Penalty, Schedule, Seal, Target};
use leko_core::store::NativeStore;
use leko_core::TechnologyManagementRule;

pub const AT: &str = "2026-01-01T00:00:00Z";

pub fn temp_dir(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("leko-cli-proof-{}-{}", std::process::id(), label));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

pub fn rule(id: &str, seal: Seal, pass: Pass) -> TechnologyManagementRule {
    TechnologyManagementRule {
        id: id.into(),
        name: id.into(),
        enabled: true,
        target: Target::SpecificApps { apps: vec!["com.example.Bad".into()] },
        schedule: Schedule::default(),
        penalty: Some(Penalty::ForceClosePenalty),
        pass,
        seal,
        created_at: AT.into(),
        updated_at: AT.into(),
    }
}

pub fn save_rules(dir: &Path, rules: Vec<TechnologyManagementRule>) -> PathBuf {
    let store = dir.join("rules.json");
    leko_core::store::save(&store, &NativeStore { version: 1, rules }).unwrap();
    store
}

/// One command on a clock that starts at AT and moves one second per reading.
pub fn scripted(args: &[&str], answers: &[&str]) -> (i32, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = leko_cli::commands::proofs::run_scripted(args, answers, AT, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

/// The prompt text, shared so an answer source can read what was asked.
#[derive(Clone, Default)]
pub struct SharedPrompt(pub Rc<RefCell<Vec<u8>>>);

impl SharedPrompt {
    pub fn text(&self) -> String {
        String::from_utf8(self.0.borrow().clone()).unwrap()
    }
}

impl Write for SharedPrompt {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Types back the last line of the prompt (the challenge), optionally with one letter changed.
pub struct EchoAnswers {
    pub prompt: SharedPrompt,
    pub typo: bool,
}

impl AnswerSource for EchoAnswers {
    fn read_answer(&mut self, _wait: Duration) -> Result<String, String> {
        let text = self.prompt.text();
        let mut line = text.lines().rfind(|line| !line.trim().is_empty()).unwrap_or_default().to_string();
        if self.typo {
            let first = line.remove(0);
            line.insert(0, if first == 'x' { 'y' } else { 'x' });
        }
        Ok(line)
    }
}

/// Runs a command whose answer source types back the challenge it was shown.
pub fn echoed(args: &[&str], typo: bool, step_seconds: i64) -> (i32, String, String) {
    let prompt = SharedPrompt::default();
    let mut writer = prompt.clone();
    let mut answers = EchoAnswers { prompt: prompt.clone(), typo };
    let mut now = stepping_clock(AT, step_seconds);
    let mut sleeper = RecordingSleeper::default();
    let raw: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut out = Vec::new();
    let code = {
        let mut env = ProofEnv { now: &mut now, answers: &mut answers, prompt: &mut writer, sleeper: &mut sleeper, runner: None };
        leko_cli::run_with_env(&raw, &mut out, &mut env)
    };
    (code, String::from_utf8(out).unwrap(), prompt.text())
}
