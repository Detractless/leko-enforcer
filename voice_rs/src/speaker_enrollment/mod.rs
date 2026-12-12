//! The voice sample and voiceprint refresh themselves from the user's own accepted turns. The
//! isolation worker hands this module each finished turn once Kroko's text verdict arrives
//! (decision D7); clean solo turns go into a ring in worker memory only (D6), the first pair is
//! seeded after 3 of them, and every 20 more a candidate pair is built and promoted only if it
//! is safe. Files are written atomically with `*.prev` copies (`store`).

pub mod refresh;
pub mod ring;
pub mod store;

use std::path::PathBuf;

use alkove_core::timbre::Voiceprint;

use crate::isolation::speaker_gate::gate::SpeakerGate;
use ring::{check, Mode, Ring, TurnFacts};

/// What happened to an offered turn.
#[derive(Debug, PartialEq)]
pub enum Offer {
    /// Kept out of the ring, and why.
    Skipped(&'static str),
    /// In the ring.
    Accepted,
    /// In the ring, and the first pair was written.
    Seeded,
    /// In the ring, and a refreshed pair replaced the old one.
    Refreshed,
    /// In the ring, but the pair could not be written or the candidate was refused.
    Refused(String),
}

pub struct Enrollment {
    dir: PathBuf,
    ring: Ring,
    /// Accepted turns ever (the file's count plus this run's).
    count: u32,
    since_refresh: u32,
}

impl Enrollment {
    pub fn new(dir: PathBuf) -> Enrollment {
        let count = store::read_count(&dir);
        Enrollment { dir, ring: Ring::default(), count, since_refresh: 0 }
    }

    pub fn count(&self) -> u32 {
        self.count
    }

    /// Offer one finished turn. `current` is the print the turn was gated on, if any.
    pub fn offer(&mut self, gate: &mut SpeakerGate, current: Option<&Voiceprint>, facts: &TurnFacts) -> Offer {
        if let Err(why) = check(facts) {
            return Offer::Skipped(why);
        }
        self.ring.push(&facts.pcm);
        self.count += 1;
        self.since_refresh += 1;
        let result = match (facts.mode, current) {
            (Mode::WithSample, Some(print)) if self.since_refresh >= refresh::REFRESH_EVERY => {
                self.since_refresh = 0;
                refresh::refresh(&self.dir, gate, &self.ring, print, self.count).map(|()| Offer::Refreshed)
            }
            (Mode::WithSample, _) => return Offer::Accepted,
            _ if refresh::can_seed(&self.ring) => refresh::seed(&self.dir, gate, &self.ring, self.count).map(|()| Offer::Seeded),
            _ => return Offer::Accepted,
        };
        result.unwrap_or_else(|why| {
            eprintln!("[leko-voice] voice sample not updated: {why}");
            Offer::Refused(why)
        })
    }
}
