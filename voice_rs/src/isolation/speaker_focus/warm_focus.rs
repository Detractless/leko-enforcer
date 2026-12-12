//! One alkove `Focus` kept warm across turns. The 2.3 MB model, its print and the 3 s voice
//! sample are read once; each turn only calls `reset()` (which keeps the sample's keys and
//! values), steps the prime, and steps the turn's whole 256-sample hops as they arrive. At the
//! end the rest of the last hop and one more hop of zeros are stepped, the first 256 output
//! samples (the lag) are dropped, and the output is cut to the input length. All Focus work runs
//! inside `fp::exact`, as the alkove bindings require.

use std::sync::Arc;
use std::time::Instant;

use alkove_core::{fp, Focus};
use alkove_engine::Model;

use super::prime::{prime_audio, HOP};

pub struct WarmFocus {
    focus: Focus,
    prime: Vec<f32>,
    /// Input not yet stepped (less than one hop between pushes).
    pending: Vec<f32>,
    /// Every output sample of this turn so far, the lag included.
    out: Vec<f32>,
    input_len: usize,
    split_ms: f64,
}

impl WarmFocus {
    /// A Focus told the print and, when it is a valid 1 s or longer sample, the voice sample.
    pub fn new(model: &Arc<Model>, print: Option<&[f32]>, sample: Option<&[f32]>) -> Result<WarmFocus, String> {
        let mut focus = Focus::new(model).map_err(|e| format!("focus: {e}"))?;
        focus.set_print(print);
        let told = sample.is_some_and(|s| fp::exact(|| focus.set_sample(Some(s), false)));
        if sample.is_some() && !told {
            eprintln!("[leko-voice] voice sample was not taken by Focus, the print alone is used");
        }
        let prime = match sample {
            Some(s) if told => prime_audio(s),
            _ => Vec::new(),
        };
        Ok(WarmFocus { focus, prime, pending: Vec::new(), out: Vec::new(), input_len: 0, split_ms: 0.0 })
    }

    /// True when Focus took a voice sample.
    pub fn has_sample(&self) -> bool {
        self.focus.has_sample()
    }

    /// Milliseconds spent in Focus for this turn (the prime included).
    pub fn split_ms(&self) -> f64 {
        self.split_ms
    }

    /// Start a turn: clear the net state, then step the prime and drop its output.
    pub fn begin_turn(&mut self) {
        let t = Instant::now();
        self.pending.clear();
        self.out.clear();
        self.input_len = 0;
        let mut scratch = [0.0f32; HOP];
        fp::exact(|| {
            self.focus.reset();
            for hop in self.prime.chunks_exact(HOP) {
                self.focus.step(hop, &mut scratch);
            }
        });
        self.split_ms = t.elapsed().as_secs_f64() * 1000.0;
    }

    /// Step every whole hop now available; the rest waits for the next push.
    pub fn push(&mut self, pcm: &[f32]) {
        let t = Instant::now();
        self.input_len += pcm.len();
        self.pending.extend_from_slice(pcm);
        let whole = self.pending.len() / HOP * HOP;
        let mut hop_out = [0.0f32; HOP];
        fp::exact(|| {
            for hop in self.pending[..whole].chunks_exact(HOP) {
                self.focus.step(hop, &mut hop_out);
                self.out.extend_from_slice(&hop_out);
            }
        });
        self.pending.drain(..whole);
        self.split_ms += t.elapsed().as_secs_f64() * 1000.0;
    }

    /// End the turn: flush the lag and return the output, exactly as long as the input.
    pub fn finish(&mut self) -> Vec<f32> {
        if self.input_len == 0 {
            return Vec::new();
        }
        let t = Instant::now();
        let mut tail = std::mem::take(&mut self.pending);
        tail.resize(tail.len().div_ceil(HOP) * HOP + HOP, 0.0);
        let mut hop_out = [0.0f32; HOP];
        fp::exact(|| {
            for hop in tail.chunks_exact(HOP) {
                self.focus.step(hop, &mut hop_out);
                self.out.extend_from_slice(&hop_out);
            }
        });
        self.split_ms += t.elapsed().as_secs_f64() * 1000.0;
        let lag = self.focus.lag();
        let audio = self.out[lag..lag + self.input_len].to_vec();
        self.out.clear();
        self.input_len = 0;
        audio
    }

    /// The whole turn in one call: begin, push, finish.
    pub fn process(&mut self, pcm: &[f32]) -> Vec<f32> {
        self.begin_turn();
        self.push(pcm);
        self.finish()
    }
}
