//! The speaker gate: alkove's own `timbre::verify` at `Level::Lenient` on the turn the user
//! spoke (the quiet speech gain applied). A turn shorter than Timbre's minimum is let through
//! with a "short" log (decision D2); a rejected turn is dropped before STT.

use std::sync::Arc;

use alkove_core::timbre::{self, Center, Level, Timbre, Voiceprint};
use alkove_core::fp;
use alkove_engine::Model;

/// What the gate decided about one turn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Decision {
    /// Same voice as the print.
    Same(f64),
    /// Another voice: drop the turn.
    Other(f64),
    /// Under `Timbre::min()` samples: no check, the turn goes to STT.
    Short,
}

impl Decision {
    /// True when the turn goes on to STT.
    pub fn passes(self) -> bool {
        !matches!(self, Decision::Other(_))
    }

    /// One reply field set, also the gate's log: `gate=same score=0.512 turn=48000`.
    pub fn log(self, turn_len: usize) -> String {
        match self {
            Decision::Same(s) => format!("gate=same score={s:.3} turn={turn_len}"),
            Decision::Other(s) => format!("gate=other score={s:.3} turn={turn_len}"),
            Decision::Short => format!("gate=short score=none turn={turn_len}"),
        }
    }
}

pub struct SpeakerGate {
    timbre: Timbre,
}

impl SpeakerGate {
    pub fn new(model: &Arc<Model>) -> Result<SpeakerGate, String> {
        Ok(SpeakerGate { timbre: Timbre::new(model).map_err(|e| format!("timbre: {e}"))? })
    }

    /// The shortest turn Timbre embeds, in samples.
    pub fn min(&self) -> usize {
        self.timbre.min()
    }

    /// The windows of `pcm`, for `timbre::verify`.
    pub fn centers(&mut self, pcm: &[f32]) -> Result<Vec<Center>, String> {
        fp::exact(|| self.timbre.windows(pcm)).map_err(|e| format!("timbre: {e}"))
    }

    /// A voiceprint of `pcm` (its trimmed mean window), source `raw`.
    pub fn embed(&mut self, pcm: &[f32]) -> Result<Voiceprint, String> {
        fp::exact(|| self.timbre.embed(pcm, "raw")).map_err(|e| format!("timbre: {e}"))
    }

    /// Does `pcm` sound like the voice in `print`, at `level`?
    pub fn verify(&mut self, print: &Voiceprint, pcm: &[f32], level: Level) -> Result<timbre::Verdict, String> {
        let voice = self.centers(pcm)?;
        Ok(timbre::verify(print, &voice, level))
    }

    /// Gate one turn at `Lenient`. A short turn passes unchecked; an embed error fails open.
    pub fn decide(&mut self, print: &Voiceprint, pcm: &[f32]) -> Decision {
        if pcm.len() < self.min() {
            return Decision::Short;
        }
        match self.verify(print, pcm, Level::Lenient) {
            Ok(v) if v.same => Decision::Same(v.score),
            Ok(v) => Decision::Other(v.score),
            Err(e) => {
                eprintln!("[leko-voice] speaker gate could not check the turn, it goes on: {e}");
                Decision::Short
            }
        }
    }
}
