//! One push-to-talk turn through the warm split and the speaker gate. `begin` picks up a
//! changed `voiceprint.json` or `voice_sample.wav` (rebuilding Focus between turns, outside the
//! release time), `push` feeds the hold's audio, and `end` flushes Focus, blends, then gates.
//! After Kroko's text verdict, `set_text` offers the turn to enrollment (decision D7).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use alkove_core::timbre::Voiceprint;
use alkove_core::Models;
use alkove_engine::Model;

use crate::isolation::speaker_focus::WarmFocus;
use crate::isolation::speaker_gate::focus_files::{changed, load_pair, Pair};
use crate::isolation::speaker_gate::gate::{Decision, SpeakerGate};
use crate::isolation::speaker_gate::turn_blend::{blend, gained, rms};
use crate::isolation::verdict::quantize;
use crate::speaker_enrollment::ring::{Mode, TurnFacts};
use crate::speaker_enrollment::{Enrollment, Offer};

/// One finished turn: the reply line and, when it goes on to STT, its 16-bit samples.
pub struct Reply {
    pub line: String,
    pub audio: Vec<i16>,
}

/// What enrollment needs to know about the last turn, until the text verdict arrives.
struct Pending {
    pcm: Vec<f32>,
    raw_rms: f32,
    lenient: bool,
    ratio: f32,
    mode: Mode,
}

pub struct TurnEngine {
    dir: PathBuf,
    focus_model: Arc<Model>,
    gate: SpeakerGate,
    pair: Pair,
    focus: Option<WarmFocus>,
    enroll: Enrollment,
    input: Vec<f32>,
    pending: Option<Pending>,
    /// How many times Focus was built from the files (the first build counts).
    pub rebuilds: u32,
}

impl TurnEngine {
    /// `dir` is the support folder holding `voiceprint.json` and `voice_sample.wav`.
    pub fn new(models: &Models, dir: PathBuf) -> Result<TurnEngine, String> {
        let focus_model = models.focus.clone().ok_or("focus model is missing")?;
        let timbre = models.timbre.as_ref().ok_or("timbre model is missing")?;
        Ok(TurnEngine {
            gate: SpeakerGate::new(timbre)?,
            enroll: Enrollment::new(dir.clone()),
            dir,
            focus_model,
            pair: Pair::default(),
            focus: None,
            input: Vec::new(),
            pending: None,
            rebuilds: 0,
        })
    }

    pub fn gate_min(&self) -> usize {
        self.gate.min()
    }

    /// The print the next turn is gated on.
    pub fn print(&self) -> Option<&Voiceprint> {
        self.pair.print.as_ref()
    }

    /// Read the files again when they changed, and build Focus for the print and sample.
    fn refresh_files(&mut self) {
        if self.rebuilds > 0 && !changed(&self.dir, &self.pair) {
            return;
        }
        self.pair = load_pair(&self.dir);
        self.rebuilds += 1;
        self.focus = self.pair.print.as_ref().and_then(|p| {
            WarmFocus::new(&self.focus_model, Some(p.embedding()), self.pair.sample.as_deref())
                .map_err(|e| eprintln!("[leko-voice] split not available, turns go on unsplit: {e}"))
                .ok()
        });
    }

    fn mode(&self) -> Mode {
        match (&self.pair.print, &self.focus) {
            (None, _) => Mode::NoPrint,
            (Some(_), Some(f)) if f.has_sample() => Mode::WithSample,
            _ => Mode::PrintOnly,
        }
    }

    /// Start a turn.
    pub fn begin(&mut self) {
        self.refresh_files();
        self.input.clear();
        self.pending = None;
        if let Some(f) = self.focus.as_mut() {
            f.begin_turn();
        }
    }

    /// More of the hold's raw audio.
    pub fn push(&mut self, pcm: &[f32]) {
        self.input.extend_from_slice(pcm);
        if let Some(f) = self.focus.as_mut() {
            f.push(pcm);
        }
    }

    /// Finish the turn with the rest of the recording and the turn's quiet speech `gain`.
    pub fn end(&mut self, tail: &[f32], gain: f32) -> Reply {
        let t = Instant::now();
        self.push(tail);
        let input = std::mem::take(&mut self.input);
        let split = self.focus.as_mut().map(WarmFocus::finish);
        let out = match &split {
            Some(s) => blend(s, &input, gain, 1.0),
            None => gained(&input, gain),
        };
        let release_ms = t.elapsed().as_secs_f64() * 1000.0;
        let split_ms = self.focus.as_ref().map_or(0.0, WarmFocus::split_ms);
        let heard = gained(&input, gain);
        let mode = self.mode();
        let decision = self.pair.print.as_ref().map(|p| self.gate.decide(p, &heard));
        let keep = decision.is_none_or(Decision::passes);
        let log = decision.map_or_else(|| format!("gate=none turn={}", input.len()), |d| d.log(input.len()));
        let ratio = split.as_deref().map_or(1.0, |s| rms(s) / rms(&input).max(1e-9));
        self.pending = keep.then(|| Pending {
            raw_rms: rms(&input),
            lenient: decision.is_none_or(|d| matches!(d, Decision::Same(_))),
            pcm: heard,
            ratio,
            mode,
        });
        let audio = if keep { quantize(&out) } else { Vec::new() };
        let compute_ms = t.elapsed().as_secs_f64() * 1000.0;
        let mode_name = match mode {
            Mode::WithSample => "sample",
            Mode::PrintOnly => "print",
            Mode::NoPrint => "none",
        };
        let line = format!(
            "{} {log} mode={mode_name} ratio={ratio:.3} audio={} release_ms={release_ms:.1} split_ms={split_ms:.1} compute_ms={compute_ms:.1} rebuilds={}",
            if keep { "MATCH" } else { "REJECT" },
            audio.len(),
            self.rebuilds
        );
        eprintln!("[leko-voice] speaker {line}");
        Reply { line, audio }
    }

    /// A whole turn in one request (the batch path).
    pub fn batch(&mut self, pcm: &[f32]) -> Reply {
        self.begin();
        self.end(pcm, 1.0)
    }

    /// Kroko's text verdict for the last turn: offer it to enrollment.
    pub fn set_text(&mut self, text_ok: bool) -> Option<Offer> {
        let p = self.pending.take()?;
        let facts = TurnFacts { pcm: p.pcm, raw_rms: p.raw_rms, lenient: p.lenient, ratio: p.ratio, text_ok, mode: p.mode };
        let offer = self.enroll.offer(&mut self.gate, self.pair.print.as_ref(), &facts);
        eprintln!("[leko-voice] enrollment {offer:?} count={}", self.enroll.count());
        Some(offer)
    }
}
