//! How the calls are going. A run of failures pauses the Teacher for a while; words in a failed
//! call's output that mean the CLI is signed out turn it off until `teacher.toml` changes or the
//! worker restarts. Only counts and the one log line are kept, never the user's words.

use std::time::{Duration, Instant};

use crate::teacher::settings::Settings;

#[derive(Debug, Default)]
pub struct Health {
    fails: u32,
    paused_until: Option<Instant>,
    logged_out: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    None,
    Paused,
    LoggedOut,
}

impl Health {
    pub fn block(&self) -> Block {
        if self.logged_out {
            Block::LoggedOut
        } else if self.paused_until.is_some_and(|until| Instant::now() < until) {
            Block::Paused
        } else {
            Block::None
        }
    }

    pub fn ok(&mut self) {
        self.fails = 0;
    }

    /// Counts a failed call. `output` is what the CLI printed, read only for the sign out words.
    pub fn failed(&mut self, settings: &Settings, output: &str) {
        let low = output.to_lowercase();
        if settings.logged_out.iter().any(|phrase| !phrase.is_empty() && low.contains(phrase.as_str())) {
            if !self.logged_out {
                eprintln!("[leko-voice] teacher: the CLI is signed out; the teacher is off until teacher.toml changes or the worker restarts");
            }
            self.logged_out = true;
            return;
        }
        self.fails += 1;
        if settings.pause_after_failures > 0 && self.fails >= settings.pause_after_failures {
            self.fails = 0;
            self.paused_until = Some(Instant::now() + Duration::from_secs(settings.pause_minutes * 60));
            eprintln!("[leko-voice] teacher: paused for {} minutes after repeated failures", settings.pause_minutes);
        }
    }

    /// A changed `teacher.toml` gives a signed out CLI another try.
    pub fn settings_changed(&mut self) {
        self.logged_out = false;
    }
}
