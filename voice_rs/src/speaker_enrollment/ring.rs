//! Which turns may teach the voice sample and print, and the in-memory ring that keeps them
//! (decision D6: no recording of a turn is kept on disk). A turn is accepted only when it is a
//! clean solo turn: it passed the gate at `Lenient`, its split kept enough of the voice, it is
//! long and loud enough, and Kroko heard real words.

use std::collections::VecDeque;

use crate::isolation::speaker_focus::prime::loudest_start;

/// 1.5 s at 16 kHz: the shortest turn that may enter, and the most speech taken from one turn.
pub const TAKE: usize = 24_000;
pub const MIN_RMS: f32 = 0.002;
/// Split ratio needed with an active voice sample, and with a print but no sample yet.
pub const RATIO_WITH_SAMPLE: f32 = 0.80;
pub const RATIO_PRINT_ONLY: f32 = 0.55;
/// Turns kept for the print (3 to 6 s of speech) and for the refresh check.
pub const RING_TURNS: usize = 4;
pub const RECENT_TURNS: usize = 20;

/// How the turn was split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Focus knew a voice sample.
    WithSample,
    /// A print only.
    PrintOnly,
    /// Fresh install: no print, the turn passed unsplit and ungated.
    NoPrint,
}

/// What the worker knows about a finished turn once Kroko's text verdict arrives.
pub struct TurnFacts {
    /// The turn at the quiet speech gain, the audio the gate heard.
    pub pcm: Vec<f32>,
    /// RMS of the recording before the gain.
    pub raw_rms: f32,
    pub lenient: bool,
    /// RMS of the split over RMS of the input.
    pub ratio: f32,
    pub text_ok: bool,
    pub mode: Mode,
}

/// Ok when the turn may enter the ring, else the first rule it failed.
pub fn check(f: &TurnFacts) -> Result<(), &'static str> {
    if !f.lenient {
        return Err("not the user's voice");
    }
    match f.mode {
        Mode::WithSample if f.ratio < RATIO_WITH_SAMPLE => return Err("split kept too little of the voice"),
        Mode::PrintOnly if f.ratio < RATIO_PRINT_ONLY => return Err("split kept too little of the voice"),
        _ => {}
    }
    if f.pcm.len() < TAKE {
        return Err("shorter than 1.5 s");
    }
    if f.raw_rms < MIN_RMS {
        return Err("too quiet");
    }
    if !f.text_ok {
        return Err("no real words");
    }
    Ok(())
}

/// True when `text` is more than a lone filler word.
pub fn text_is_enrollable(text: &str) -> bool {
    const FILLERS: [&str; 10] = ["um", "uh", "hm", "hmm", "mm", "mmm", "ah", "oh", "er", "huh"];
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).collect();
    match words.as_slice() {
        [] => false,
        [one] => !FILLERS.contains(one),
        _ => true,
    }
}

/// True when `text` is nothing but one filler ("Yeah.", "Mm-hmm", "uh huh"): what Kroko makes
/// of near silence. The card mic does not type it when the turn held hardly any speech.
pub fn is_lone_filler(text: &str) -> bool {
    const FILLERS: [&str; 15] = ["um", "uh", "hm", "hmm", "mm", "mmm", "ah", "oh", "er", "huh", "yeah", "yep", "mhm", "mmhmm", "uhhuh"];
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).collect();
    !words.is_empty() && words.len() <= 2 && FILLERS.contains(&words.concat().as_str())
}

/// The loudest 1.5 s of a turn (a turn under 1.5 s, only seen by the lab's print build, whole).
pub fn take(pcm: &[f32]) -> Vec<f32> {
    if pcm.len() <= TAKE {
        return pcm.to_vec();
    }
    let at = loudest_start(pcm, TAKE);
    pcm[at..at + TAKE].to_vec()
}

#[derive(Default)]
pub struct Ring {
    speech: VecDeque<Vec<f32>>,
    recent: VecDeque<Vec<f32>>,
}

impl Ring {
    /// Keep an accepted turn: 1.5 s of its speech for the print, the whole turn for the check.
    pub fn push(&mut self, pcm: &[f32]) {
        self.speech.push_back(take(pcm));
        self.recent.push_back(pcm.to_vec());
        if self.speech.len() > RING_TURNS {
            self.speech.pop_front();
        }
        if self.recent.len() > RECENT_TURNS {
            self.recent.pop_front();
        }
    }

    pub fn turns(&self) -> usize {
        self.speech.len()
    }

    /// All ring speech joined, oldest first.
    pub fn speech(&self) -> Vec<f32> {
        self.speech.iter().flatten().copied().collect()
    }

    /// The last accepted turns, for the refresh check.
    pub fn recent(&self) -> impl Iterator<Item = &[f32]> {
        self.recent.iter().map(Vec::as_slice)
    }

    pub fn recent_len(&self) -> usize {
        self.recent.len()
    }
}

#[cfg(test)]
mod tests {
    use super::is_lone_filler;

    #[test]
    fn a_lone_filler_is_told_from_real_words() {
        for filler in ["yeah", "Yeah.", "Mm-hmm.", "mhm", "uh huh", "Uh-huh!", "Hmm"] {
            assert!(is_lone_filler(filler), "{filler:?} is a lone filler");
        }
        for words in ["", "yeah that works", "open mail", "oh yeah", "no", "yes", "okay"] {
            assert!(!is_lone_filler(words), "{words:?} is not a lone filler");
        }
        println!("a lone filler is told from real words: ok");
    }
}
