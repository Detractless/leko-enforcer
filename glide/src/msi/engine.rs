use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, TryLockError};
use std::time::Instant;

#[cfg(target_os = "macos")]
use crate::msi::metal::{context::archive_path_for, MetalContext, MetalRunner};
use crate::msi::gemm_q8::q8_forced_off;
use crate::msi::packed_weights::PackedWeights;
use crate::msi::q8_cpu::forward_pass::{cpu_forward, fill_pos_ids};
use crate::msi::q8_cpu::{Q8Weights, Workspace};
use crate::types::DecisionError;

/// Padding allowed in one length group, as a share of the group's token rows (plan step 5).
pub const MAX_GROUP_PADDING: f64 = 0.10;

/// Tokens from each row's first real token to the row end, so left padding is not counted.
/// At least 2, because pooling reads the last two positions.
pub fn row_spans(mask: &[i64], batch: usize, seq_len: usize) -> Vec<usize> {
    mask.chunks_exact(seq_len.max(1))
        .take(batch)
        .map(|row| (seq_len - row.iter().position(|&m| m != 0).unwrap_or(seq_len)).max(2).min(seq_len))
        .collect()
}

/// Item indexes grouped by span: shortest first, and a group takes the next item only while its
/// padding stays within `MAX_GROUP_PADDING` of the group's rows (items times longest span).
pub fn length_groups(spans: &[usize]) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..spans.len()).collect();
    order.sort_by_key(|&i| spans[i]);
    let (mut groups, mut real): (Vec<Vec<usize>>, usize) = (Vec::new(), 0);
    for i in order {
        let rows = groups.last().map_or(0, |g| (g.len() + 1) * spans[i]);
        match groups.last_mut() {
            Some(g) if (rows - real - spans[i]) as f64 <= MAX_GROUP_PADDING * rows as f64 => {
                g.push(i);
                real += spans[i];
            }
            _ => {
                groups.push(vec![i]);
                real = spans[i];
            }
        }
    }
    groups
}

/// Set to 1 to time the CPU forward pass by stage. Read once per forward; off costs one check.
pub const CPU_STAGES_ENV: &str = "LEKO_GLIDE_CPU_STAGES";
pub(crate) const GEMM: usize = 0;
pub(crate) const ATTENTION: usize = 1;
pub(crate) const OTHER: usize = 2;
const WHOLE: usize = 3;
static STAGE_NS: [AtomicU64; 4] = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];

/// Milliseconds spent in the CPU forward passes since the last call, as
/// `[gemm, attention, norms and other, whole pass]`, then reset to zero. The whole pass is
/// timed on its own clock around the forward call. All zero when the timers are off.
pub fn take_cpu_stage_ms() -> [f64; 4] {
    std::array::from_fn(|i| STAGE_NS[i].swap(0, Ordering::Relaxed) as f64 / 1e6)
}

/// Lap clock: each `lap` books the time since the last lap to one stage. It only reads the
/// clock, so the math and the thread layout are the same with it on or off.
pub(crate) struct StageClock(pub(crate) Option<Instant>);

impl StageClock {
    pub(crate) fn lap(&mut self, stage: usize) {
        if let Some(last) = self.0.as_mut() {
            let now = Instant::now();
            STAGE_NS[stage].fetch_add((now - *last).as_nanos() as u64, Ordering::Relaxed);
            *last = now;
        }
    }
}

/// The `.glidem-q8` next to `weights_path`, used only when it checks out against the FP16
/// file. Any problem is reported on stderr and the session runs FP16.
fn load_q8(weights_path: &Path, weights: &PackedWeights) -> Option<Q8Weights> {
    let path = weights_path.with_extension("glidem-q8");
    if q8_forced_off() || !path.is_file() {
        return None;
    }
    match Q8Weights::open(&path).and_then(|q| q.check_source(weights_path, weights).map(|()| q)) {
        Ok(q) => Some(q),
        Err(e) => {
            eprintln!("glide: ignoring {}: {e}", path.display());
            None
        }
    }
}

/// Loaded MSI session (16 KiB-aligned `mmap` weights + optional Apple Silicon Metal runner).
/// On the CPU it also holds the q8 weights when a matching `.glidem-q8` was found, and one
/// reusable forward workspace. On Metal the runner holds the q8 weights instead.
pub struct MsiSession {
    weights: PackedWeights,
    q8: Option<Q8Weights>,
    workspace: Mutex<Workspace>,
    #[cfg(target_os = "macos")]
    metal: Option<MetalRunner>,
}

impl MsiSession {
    /// Memory-map `.glidem` weights and initialize Metal runner if `use_metal` is true.
    pub fn open(weights_path: &Path, use_metal: bool) -> Result<Self, DecisionError> {
        let weights = PackedWeights::open(weights_path)?;
        #[cfg(target_os = "macos")]
        let metal = if use_metal {
            let ctx = MetalContext::new(&archive_path_for(weights_path))?;
            // Metal wraps the q8 map by whole 16 KiB pages, which only Apple Silicon has.
            let q8 = if cfg!(target_arch = "aarch64") { load_q8(weights_path, &weights) } else { None };
            Some(MetalRunner::new(ctx, &weights, q8)?)
        } else {
            None
        };
        #[cfg(not(target_os = "macos"))]
        let _ = use_metal;
        #[cfg(target_os = "macos")]
        let on_cpu = metal.is_none();
        #[cfg(not(target_os = "macos"))]
        let on_cpu = true;
        let q8 = if on_cpu { load_q8(weights_path, &weights) } else { None };
        Ok(Self {
            weights,
            q8,
            workspace: Mutex::new(Workspace::default()),
            #[cfg(target_os = "macos")]
            metal,
        })
    }

    /// A CPU session on `weights_path` with exactly the given q8 weights (or none), so the
    /// tests can run FP16 and q8 on one model.
    #[cfg(test)]
    pub(crate) fn open_cpu_with(weights_path: &Path, q8: Option<Q8Weights>) -> Result<Self, DecisionError> {
        let mut session = Self::open(weights_path, false)?;
        session.q8 = q8;
        Ok(session)
    }

    /// `"q8"` when the forward (CPU or Metal) runs the q8 weights, `"fp16"` otherwise.
    pub fn weights_kind(&self) -> &'static str {
        #[cfg(target_os = "macos")]
        let on_metal = self.metal.as_ref().is_some_and(MetalRunner::uses_q8);
        #[cfg(not(target_os = "macos"))]
        let on_metal = false;
        if on_metal || self.q8.is_some() {
            "q8"
        } else {
            "fp16"
        }
    }

    /// Heap bytes the shared forward workspace holds now.
    pub fn workspace_bytes(&self) -> usize {
        self.workspace.lock().unwrap_or_else(|p| p.into_inner()).bytes()
    }

    /// Run a batched ModernBERT forward pass over left-padded `(input_ids, attention_mask)`.
    /// Items run in length groups (`length_groups`) with the shared left padding cut off, and
    /// come back in the original order. An empty batch returns an empty result.
    pub fn forward_batch_ids(
        &self,
        ids: &[i64],
        mask: &[i64],
        batch: usize,
        seq_len: usize,
    ) -> Result<Vec<Vec<f32>>, DecisionError> {
        if batch == 0 && ids.is_empty() && mask.is_empty() {
            return Ok(Vec::new());
        }
        if batch == 0 || seq_len < 2 || ids.len() != batch * seq_len || mask.len() != batch * seq_len {
            return Err(DecisionError::InvalidInput("invalid batch tensor dimensions".to_string()));
        }
        #[cfg(target_os = "macos")]
        let on_cpu = self.metal.is_none();
        #[cfg(not(target_os = "macos"))]
        let on_cpu = true;
        let timed = on_cpu && std::env::var_os(CPU_STAGES_ENV).is_some_and(|v| v == "1");
        let mut whole = StageClock(timed.then(Instant::now));
        let out = self.forward_groups(ids, mask, batch, seq_len, timed);
        whole.lap(WHOLE);
        out
    }

    /// The length groups of one validated batch, run one after another.
    fn forward_groups(
        &self,
        ids: &[i64],
        mask: &[i64],
        batch: usize,
        seq_len: usize,
        timed: bool,
    ) -> Result<Vec<Vec<f32>>, DecisionError> {
        let spans = row_spans(mask, batch, seq_len);
        let mut out = vec![Vec::new(); batch];
        for g in length_groups(&spans) {
            let len = spans[*g.last().expect("a group is never empty")];
            if g.len() == batch && len == seq_len {
                return self.forward_group(ids, mask, batch, seq_len, timed);
            }
            // Keep the last `len` positions of each row: only left padding is dropped.
            let crop = |src: &[i64]| -> Vec<i64> {
                g.iter().flat_map(|&i| &src[(i + 1) * seq_len - len..(i + 1) * seq_len]).copied().collect()
            };
            let rows = self.forward_group(&crop(ids), &crop(mask), g.len(), len, timed)?;
            for (&i, row) in g.iter().zip(rows) {
                out[i] = row;
            }
        }
        Ok(out)
    }

    /// One forward over `batch` left-padded rows of `seq_len` tokens, already validated.
    fn forward_group(
        &self,
        ids: &[i64],
        mask: &[i64],
        batch: usize,
        seq_len: usize,
        timed: bool,
    ) -> Result<Vec<Vec<f32>>, DecisionError> {
        #[cfg(target_os = "macos")]
        if let Some(ref runner) = self.metal {
            let mut pos_ids = vec![0i64; batch * seq_len];
            fill_pos_ids(mask, batch, seq_len, &mut pos_ids);
            return runner.forward_batch_ids(&self.weights, ids, mask, &pos_ids, batch, seq_len);
        }
        let mut clock = StageClock(timed.then(Instant::now));
        // A call made while another holds the shared workspace uses its own, so none waits.
        let mut guard = match self.workspace.try_lock() {
            Ok(g) => Some(g),
            Err(TryLockError::Poisoned(p)) => Some(p.into_inner()),
            Err(TryLockError::WouldBlock) => None,
        };
        let mut spare = Workspace::default();
        let ws = guard.as_deref_mut().unwrap_or(&mut spare);
        let out = cpu_forward(&self.weights, self.q8.as_ref(), ws, ids, mask, batch, seq_len, &mut clock);
        ws.trim();
        out
    }
}
