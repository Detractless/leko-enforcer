//! Seeding and refreshing the voice sample and voiceprint from the ring of accepted turns.
//! Seeding writes the first pair after 3 accepted turns. Every 20 accepted turns a candidate is
//! built; it replaces the current pair only if it still sounds like the user: it verifies at
//! `Balanced` against at least 2/3 of the last 20 accepted turns, and the current print verifies
//! the candidate sample at `Lenient`.

use std::path::Path;

use alkove_core::timbre::{Level, Voiceprint};

use crate::isolation::speaker_gate::focus_files::SAMPLE_LEN;
use crate::isolation::speaker_gate::gate::SpeakerGate;
use crate::speaker_enrollment::ring::Ring;
use crate::speaker_enrollment::store::{print_json, replace_pair};

/// Accepted turns that seed the first pair, and between two refreshes.
pub const SEED_TURNS: usize = 3;
pub const REFRESH_EVERY: u32 = 20;
/// 3 s of speech, at least, before the first pair is written.
pub const SEED_SPEECH: usize = 48_000;

/// A candidate print from all ring speech and a candidate sample from its newest 3 s.
pub fn candidate(gate: &mut SpeakerGate, ring: &Ring) -> Result<(Voiceprint, Vec<f32>), String> {
    let speech = ring.speech();
    if speech.len() < SEED_SPEECH {
        return Err(format!("{} samples of speech, need {SEED_SPEECH}", speech.len()));
    }
    let print = gate.embed(&speech)?;
    Ok((print, speech[speech.len() - SAMPLE_LEN..].to_vec()))
}

/// True when the ring holds enough turns and speech for the first pair.
pub fn can_seed(ring: &Ring) -> bool {
    ring.turns() >= SEED_TURNS && ring.speech().len() >= SEED_SPEECH
}

/// Write the first pair from the ring.
pub fn seed(dir: &Path, gate: &mut SpeakerGate, ring: &Ring, count: u32) -> Result<(), String> {
    let (print, sample) = candidate(gate, ring)?;
    replace_pair(dir, &sample, &print_json(&print, count))
}

/// Check a candidate against the current pair and the last accepted turns.
pub fn check_candidate(gate: &mut SpeakerGate, current: &Voiceprint, print: &Voiceprint, sample: &[f32], recent: &[&[f32]]) -> Result<(), String> {
    let mut same = 0;
    for turn in recent {
        if gate.verify(print, turn, Level::Balanced)?.same {
            same += 1;
        }
    }
    if same * 3 < recent.len() * 2 {
        return Err(format!("the candidate matches {same} of the last {} accepted turns, needs 2/3", recent.len()));
    }
    if !gate.verify(current, sample, Level::Lenient)?.same {
        return Err("the current print does not verify the candidate sample".to_string());
    }
    Ok(())
}

/// Replace the pair with the candidate when it passes `check_candidate`; on a refusal both
/// files stay exactly as they were.
pub fn promote(dir: &Path, gate: &mut SpeakerGate, current: &Voiceprint, candidate: (&Voiceprint, &[f32]), recent: &[&[f32]], count: u32) -> Result<(), String> {
    check_candidate(gate, current, candidate.0, candidate.1, recent)?;
    replace_pair(dir, candidate.1, &print_json(candidate.0, count))
}

/// A refresh from the ring: build the candidate and promote it if safe.
pub fn refresh(dir: &Path, gate: &mut SpeakerGate, ring: &Ring, current: &Voiceprint, count: u32) -> Result<(), String> {
    let (print, sample) = candidate(gate, ring)?;
    let recent: Vec<&[f32]> = ring.recent().collect();
    promote(dir, gate, current, (&print, &sample), &recent, count)
}
