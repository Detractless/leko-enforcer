//! Attention and GeGLU kernels, chosen once per process like the GEMM kernel.
//!
//! `avx2_fma` runs on x86_64 when the CPU reports both AVX2 and FMA; `portable` (8-lane safe
//! Rust that LLVM turns into NEON or SSE) runs everywhere else; `scalar` keeps the old loops and
//! is forced with `LEKO_GLIDE_OPS=scalar`. The build needs no `-C target-cpu` flag: the AVX2 code
//! is gated per function with `#[target_feature]` and only reached after the run-time check.
//! Every kernel uses the one `exp` and `erf` in `exp_erf_poly`, except that the scalar attention
//! keeps `f32::exp` so its numbers match the code it replaced.

#[cfg(target_arch = "x86_64")]
mod attn_avx2;
mod attn_portable;
mod attn_scalar;
pub mod exp_erf_poly;

use std::sync::OnceLock;

use rayon::prelude::*;

/// Set to `scalar` to force the old attention and GeGLU loops.
pub const OPS_KERNEL_ENV: &str = "LEKO_GLIDE_OPS";

/// Which attention and GeGLU code the CPU path runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpsKernel {
    Avx2Fma,
    Portable,
    Scalar,
}

impl OpsKernel {
    /// The name `glide-cpu-bench` prints as `cpu.ops`.
    pub fn name(self) -> &'static str {
        match self {
            OpsKernel::Avx2Fma => "avx2_fma",
            OpsKernel::Portable => "portable",
            OpsKernel::Scalar => "scalar",
        }
    }
}

/// Pure choice from the platform, the two CPU features and the `LEKO_GLIDE_OPS` value.
pub fn choose_ops_kernel(x86_64: bool, avx2: bool, fma: bool, switch: Option<&str>) -> OpsKernel {
    if switch.is_some_and(|v| v.trim().eq_ignore_ascii_case("scalar")) {
        OpsKernel::Scalar
    } else if x86_64 && avx2 && fma {
        OpsKernel::Avx2Fma
    } else {
        OpsKernel::Portable
    }
}

/// `(avx2, fma)` as the running CPU reports them; both false off x86_64.
pub fn cpu_ops_features() -> (bool, bool) {
    #[cfg(target_arch = "x86_64")]
    {
        (is_x86_feature_detected!("avx2"), is_x86_feature_detected!("fma"))
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        (false, false)
    }
}

/// The kernel this process uses, picked on first call and kept.
pub fn active_ops_kernel() -> OpsKernel {
    static ACTIVE: OnceLock<OpsKernel> = OnceLock::new();
    *ACTIVE.get_or_init(|| {
        let (avx2, fma) = cpu_ops_features();
        let switch = std::env::var(OPS_KERNEL_ENV).ok();
        choose_ops_kernel(cfg!(target_arch = "x86_64"), avx2, fma, switch.as_deref())
    })
}

/// Panics instead of running AVX2 code on a CPU that lacks AVX2 or FMA.
fn require_avx2_fma() {
    let (avx2, fma) = cpu_ops_features();
    assert!(avx2 && fma, "the avx2_fma ops kernel needs a CPU with AVX2 and FMA");
}

/// One (batch, head) pair of bidirectional attention: its rows, its mask and the keys it sees.
pub struct HeadView<'a> {
    qkv: &'a [f32],
    mask: &'a [i64],
    hidden: usize,
    head: usize,
    head_dim: usize,
    window_half: Option<usize>,
    scale: f32,
    /// The first real key. Left padding is never summed over, so a padded row's lane sums
    /// round exactly as the same row alone.
    first_key: usize,
}

impl<'a> HeadView<'a> {
    /// `qkv` is one batch row's `[seq_len, 3 * hidden]` (Q, K, V per token) and `mask` its
    /// `[seq_len]` (0 = padding). Lengths are checked here once, not per key.
    pub fn new(
        qkv: &'a [f32],
        mask: &'a [i64],
        num_heads: usize,
        head: usize,
        head_dim: usize,
        window_half: Option<usize>,
    ) -> Self {
        let hidden = num_heads * head_dim;
        assert!(head < num_heads, "head {head} is out of range for {num_heads} heads");
        assert_eq!(qkv.len(), mask.len() * 3 * hidden, "qkv must hold seq_len rows of 3 * hidden");
        let scale = 1.0_f32 / (head_dim as f32).sqrt();
        let first_key = mask.iter().position(|&m| m != 0).unwrap_or(mask.len());
        HeadView { qkv, mask, hidden, head, head_dim, window_half, scale, first_key }
    }

    pub fn seq_len(&self) -> usize {
        self.mask.len()
    }

    /// Keys query `i` may see: `|i - j| <= window_half` on a local layer, all keys on a global
    /// one, never the left padding.
    pub fn key_range(&self, i: usize) -> (usize, usize) {
        let (lo, hi) = match self.window_half {
            Some(hw) => (i.saturating_sub(hw), (i + hw + 1).min(self.seq_len())),
            None => (0, self.seq_len()),
        };
        (lo.max(self.first_key).min(hi), hi)
    }

    fn part(&self, row: usize, which: usize) -> &'a [f32] {
        let base = row * 3 * self.hidden + which * self.hidden + self.head * self.head_dim;
        &self.qkv[base..base + self.head_dim]
    }

    fn q(&self, i: usize) -> &'a [f32] {
        self.part(i, 0)
    }

    fn k(&self, j: usize) -> &'a [f32] {
        self.part(j, 1)
    }

    fn v(&self, j: usize) -> &'a [f32] {
        self.part(j, 2)
    }
}

/// Scratch values one (batch, head) pair needs so that no kernel allocates: `ROWS` rows of
/// weights per key for the portable kernel, which also covers the `seq_len` the others use.
pub fn head_scratch_len(seq_len: usize) -> usize {
    attn_portable::ROWS * seq_len
}

/// Runs one (batch, head) pair into `out` (`[seq_len, head_dim]`, zeroed), with `scores`
/// (at least `seq_len` long) as scratch. Nothing is allocated per query row; the portable
/// kernel allocates its block buffers once per pair.
pub fn attend_head(kernel: OpsKernel, view: &HeadView, out: &mut [f32], scores: &mut [f32]) {
    assert_eq!(out.len(), view.seq_len() * view.head_dim, "out must be [seq_len, head_dim]");
    assert!(scores.len() >= view.seq_len(), "scores must hold seq_len values");
    match kernel {
        OpsKernel::Scalar => attn_scalar::attend_head(view, out, scores),
        OpsKernel::Portable => attn_portable::attend_head(view, out, scores),
        #[cfg(target_arch = "x86_64")]
        OpsKernel::Avx2Fma => {
            require_avx2_fma();
            // SAFETY: require_avx2_fma just confirmed the CPU has AVX2 and FMA.
            unsafe { attn_avx2::attend_head(view, out, scores) }
        }
        #[cfg(not(target_arch = "x86_64"))]
        OpsKernel::Avx2Fma => require_avx2_fma(),
    }
}

/// GeGLU over `[rows, 2 * inter]` into `act` (`[rows, inter]`): `act = gelu(gate) * up`, with
/// the gate as the first half of each row. Every kernel gives the same bits.
pub fn geglu_rows(kernel: OpsKernel, wi_out: &[f32], inter: usize, act: &mut [f32]) {
    assert_eq!(wi_out.len(), 2 * act.len(), "wi_out must be twice as wide as act");
    if kernel == OpsKernel::Avx2Fma {
        require_avx2_fma();
    }
    wi_out.par_chunks_exact(2 * inter).zip(act.par_chunks_exact_mut(inter)).for_each(|(src, dst)| {
        let (gate, up) = src.split_at(inter);
        match kernel {
            OpsKernel::Scalar => exp_erf_poly::geglu_row_scalar(gate, up, dst),
            OpsKernel::Portable => exp_erf_poly::geglu_row_lanes(gate, up, dst),
            #[cfg(target_arch = "x86_64")]
            // SAFETY: require_avx2_fma above confirmed the CPU has AVX2 and FMA.
            OpsKernel::Avx2Fma => unsafe { geglu_row_avx2(gate, up, dst) },
            #[cfg(not(target_arch = "x86_64"))]
            OpsKernel::Avx2Fma => unreachable!("require_avx2_fma panics off x86_64"),
        }
    });
}

/// The portable GeGLU row compiled with AVX2 + FMA enabled (same code, wider registers).
///
/// # Safety
/// The CPU must support AVX2 and FMA.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn geglu_row_avx2(gate: &[f32], up: &[f32], dst: &mut [f32]) {
    exp_erf_poly::geglu_row_lanes(gate, up, dst)
}

/// The shared exp over a slice with the given kernel's code: the AVX2 FMA polynomial for
/// `avx2_fma`, the plain one otherwise. Used by the error-bound tests.
pub fn exp_slice(kernel: OpsKernel, xs: &mut [f32]) {
    match kernel {
        #[cfg(target_arch = "x86_64")]
        OpsKernel::Avx2Fma => {
            require_avx2_fma();
            // SAFETY: require_avx2_fma just confirmed the CPU has AVX2 and FMA.
            unsafe { attn_avx2::exp_slice(xs) }
        }
        #[cfg(not(target_arch = "x86_64"))]
        OpsKernel::Avx2Fma => require_avx2_fma(),
        OpsKernel::Portable | OpsKernel::Scalar => exp_erf_poly::exp_poly_slice(xs),
    }
}
