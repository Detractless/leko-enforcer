//! Real seal and pass proofs for the commands that can unlock. Every proof comes from a check
//! Leko runs itself: a typed challenge, a password, the rule's own verifier, or a stored
//! countdown. These commands read only the real clock and the macOS system zone.

pub mod gather;
pub mod proof_input;
pub mod request_pass;
pub mod request_unseal;

use std::io::Write;

use leko_core::domain::ProofNow;
use leko_core::io::clock_mark::system_proof_now;
use leko_core::services::{AddonRunner, RealSleeper, Sleeper};

use proof_input::{AnswerSource, StdinAnswers};

/// Commands that can lift a seal or grant a pass, or start a Pomodoro session (a moved clock
/// could start one in the future and idle the rule now). They refuse `--at` and `--zone`.
pub const UNLOCK_COMMANDS: &[&str] = &[
    "edit-rule", "delete-rule", "queue-edit", "toggle-custom-website-rule", "remove-custom-website-rule",
    "disable-policy-pack", "enable-policy-pack", "request-pass", "request-unseal", "start-pomodoro-schedule",
];

/// Flags that once let the caller claim a proof or make up a pass. Refused on every command.
pub const SELF_CLAIMED_FLAGS: &[&str] = &[
    "--proof-typing", "--proof-task", "--proof-password", "--proof-verifier", "--elapsed-seconds",
];

/// Pass-builder flags. `create-rule` may use them to define a new rule's pass; on any other
/// command they are refused, so `request-pass` uses only the rule's own pass.
pub const PASS_BUILDER_FLAGS: &[&str] = &[
    "--pass", "--engagement-pass", "--engagement-targets", "--engagement-pass-seconds",
    "--timed-pass-minutes", "--limited-passes", "--rest-of-day-pass",
];

/// What a proof check reads from the outside world. The real one uses the system clock, stdin,
/// stderr for prompts, real sleeping and the pinned add-on runner; tests inject their own.
pub struct ProofEnv<'a> {
    pub now: &'a mut dyn FnMut() -> ProofNow,
    pub answers: &'a mut dyn AnswerSource,
    pub prompt: &'a mut dyn Write,
    pub sleeper: &'a mut dyn Sleeper,
    /// None runs the add-on the rule's spec names; a test may replace it.
    pub runner: Option<&'a dyn AddonRunner>,
}

impl ProofEnv<'_> {
    pub fn now(&mut self) -> ProofNow {
        (self.now)()
    }

    /// Shows a question on stderr, never on stdout with the results.
    pub fn ask(&mut self, text: &str) {
        let _ = writeln!(self.prompt, "{}", text);
        let _ = self.prompt.flush();
    }
}

/// Runs `body` with the real clock, stdin answers and stderr prompts.
pub fn with_real_env<T>(err: &mut dyn Write, body: impl FnOnce(&mut ProofEnv) -> T) -> T {
    let mut now = system_proof_now;
    let mut answers = StdinAnswers;
    let mut sleeper = RealSleeper;
    let mut env = ProofEnv { now: &mut now, answers: &mut answers, prompt: err, sleeper: &mut sleeper, runner: None };
    body(&mut env)
}

/// A clock for tests: starts at `start` (UTC), moves `step_seconds` on every reading, and
/// reports one steady boot whose uptime follows the same time line.
pub fn stepping_clock(start: &str, step_seconds: i64) -> impl FnMut() -> ProofNow {
    let mut utc = leko_core::clock::Moment::parse(start, chrono_tz::UTC).expect("a valid RFC 3339 start").utc;
    move || {
        let now = ProofNow {
            moment: leko_core::clock::Moment { utc, zone: chrono_tz::UTC },
            uptime_ms: utc.timestamp_millis().max(0) as u64,
            boot: "scripted-boot".to_string(),
        };
        utc += chrono::Duration::seconds(step_seconds);
        now
    }
}

/// Runs a command with `stepping_clock(start, 1)`, the given typed answers (running out is a
/// closed stdin) and a sleeper that only records, so tests never touch the real stdin or clock.
pub fn run_scripted(raw: &[&str], answers: &[&str], start: &str, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let raw: Vec<std::ffi::OsString> = raw.iter().map(std::ffi::OsString::from).collect();
    let mut now = stepping_clock(start, 1);
    let mut answers = proof_input::ScriptedAnswers::new(answers);
    let mut sleeper = leko_core::services::RecordingSleeper::default();
    let mut env = ProofEnv { now: &mut now, answers: &mut answers, prompt: err, sleeper: &mut sleeper, runner: None };
    crate::run_with_env(&raw, out, &mut env)
}

/// A clock for tests on a chosen boot: starts at `start` (UTC) with `uptime_seconds` since that
/// boot, and moves one second per reading, so a test can script a Mac restart.
pub fn booted_clock(start: &str, boot: &str, uptime_seconds: u64) -> impl FnMut() -> ProofNow {
    let mut utc = leko_core::clock::Moment::parse(start, chrono_tz::UTC).expect("a valid RFC 3339 start").utc;
    let mut uptime_ms = uptime_seconds * 1000;
    let boot = boot.to_string();
    move || {
        let now = ProofNow { moment: leko_core::clock::Moment { utc, zone: chrono_tz::UTC }, uptime_ms, boot: boot.clone() };
        utc += chrono::Duration::seconds(1);
        uptime_ms += 1000;
        now
    }
}

/// Runs a command on `booted_clock`, with no typed answers and a recording sleeper.
pub fn run_on_boot(raw: &[&str], start: &str, boot: &str, uptime_seconds: u64, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let raw: Vec<std::ffi::OsString> = raw.iter().map(std::ffi::OsString::from).collect();
    let mut now = booted_clock(start, boot, uptime_seconds);
    let mut answers = proof_input::ScriptedAnswers::new(&[]);
    let mut sleeper = leko_core::services::RecordingSleeper::default();
    let mut env = ProofEnv { now: &mut now, answers: &mut answers, prompt: err, sleeper: &mut sleeper, runner: None };
    crate::run_with_env(&raw, out, &mut env)
}
