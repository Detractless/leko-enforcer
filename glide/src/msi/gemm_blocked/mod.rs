//! Cache-blocked GEMM for the CPU path off macOS: `C[m, n] = A[m, k] @ B[n, k]^T`, B in FP16.
//!
//! The kernel is chosen once per process. The block loops pack a KC x NC block of B into
//! NR=16 wide `f32` panels and an MC x KC block of A into MR=6 wide panels, then call a 6x16
//! microkernel per tile. Tails are zero-padded panels plus a 6x16 scratch tile, so the hot loop
//! never branches on bounds. Work is split over column chunks at most NC wide, and every
//! output cell is summed over K in the same order whatever chunk it is in, so the bits are the
//! same at any thread count.

#[cfg(target_arch = "x86_64")]
mod avx2_microkernel;
mod panel_packing;
mod plain_microkernel;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

use half::f16;
use rayon::prelude::*;

/// Rows of A per microkernel tile.
pub const MR: usize = 6;
/// Columns of C per microkernel tile (two 8-wide YMM registers).
pub const NR: usize = 16;
/// Depth of one packed block, so a B micro-panel (KC x NR) stays in L1.
pub const KC: usize = 256;
/// Rows of A per packed block (a multiple of MR).
pub const MC: usize = 72;
/// Columns of C per work chunk, a multiple of NR. 256 keeps all 4 vCPUs busy on N=1024.
pub const NC: usize = 256;
const ALIGN_PAD: usize = 16;
/// Floats one worker needs: a packed B block, a packed A block and room to align to 64 bytes.
pub const WORKER_SCRATCH_FLOATS: usize = KC * NC + MC * KC + ALIGN_PAD;
/// Set to `scalar` to force the old loop on a CPU that has AVX2.
pub const GEMM_KERNEL_ENV: &str = "LEKO_GLIDE_GEMM";

/// Which matrix-product code the CPU path runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GemmKernel {
    Accelerate,
    Avx2FmaF16c,
    Scalar,
}

impl GemmKernel {
    /// The name `glide-cpu-bench` prints as `cpu.gemm`.
    pub fn name(self) -> &'static str {
        match self {
            GemmKernel::Accelerate => "accelerate",
            GemmKernel::Avx2FmaF16c => "avx2_fma_f16c",
            GemmKernel::Scalar => "scalar",
        }
    }
}

/// Pure choice from the platform, the three CPU features and the `LEKO_GLIDE_GEMM` value.
pub fn choose_gemm_kernel(
    macos: bool,
    x86_64: bool,
    avx2: bool,
    fma: bool,
    f16c: bool,
    switch: Option<&str>,
) -> GemmKernel {
    if macos {
        return GemmKernel::Accelerate;
    }
    let forced_scalar = switch.is_some_and(|v| v.trim().eq_ignore_ascii_case("scalar"));
    if !forced_scalar && x86_64 && avx2 && fma && f16c {
        GemmKernel::Avx2FmaF16c
    } else {
        GemmKernel::Scalar
    }
}

/// `(avx2, fma, f16c)` as the running CPU reports them; all false off x86_64.
pub fn cpu_gemm_features() -> (bool, bool, bool) {
    #[cfg(target_arch = "x86_64")]
    {
        (
            is_x86_feature_detected!("avx2"),
            is_x86_feature_detected!("fma"),
            is_x86_feature_detected!("f16c"),
        )
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        (false, false, false)
    }
}

/// The kernel this process uses, picked on first call and kept.
pub fn active_gemm_kernel() -> GemmKernel {
    static ACTIVE: OnceLock<GemmKernel> = OnceLock::new();
    *ACTIVE.get_or_init(|| {
        let (avx2, fma, f16c) = cpu_gemm_features();
        let switch = std::env::var(GEMM_KERNEL_ENV).ok();
        choose_gemm_kernel(
            cfg!(target_os = "macos"),
            cfg!(target_arch = "x86_64"),
            avx2,
            fma,
            f16c,
            switch.as_deref(),
        )
    })
}

/// The blocked microkernel to run, or `None` when the caller keeps its own path.
pub fn active_microkernel() -> Option<Microkernel> {
    match active_gemm_kernel() {
        GemmKernel::Avx2FmaF16c => Microkernel::avx2(),
        GemmKernel::Accelerate | GemmKernel::Scalar => None,
    }
}

/// `(b, k, n0, nc, p0, kc, dst)`: pack rows `n0..n0 + nc`, columns `p0..p0 + kc` of B.
type PackB = unsafe fn(&[f16], usize, usize, usize, usize, usize, &mut [f32]);
/// `(kc, a_panel, b_panel, c, ldc, accumulate)`: one full 6x16 tile of C.
type TileFn = unsafe fn(usize, *const f32, *const f32, *mut f32, usize, bool);

/// A B-packing function and a 6x16 tile function that the block loops call.
#[derive(Clone, Copy)]
pub struct Microkernel {
    name: &'static str,
    pack_b: PackB,
    tile: TileFn,
}

impl Microkernel {
    /// Plain Rust, runs everywhere; tests the block loops on this Mac.
    pub fn plain() -> Self {
        plain_microkernel::kernel()
    }

    /// AVX2 + FMA + F16C, or `None` when the CPU lacks any of the three.
    pub fn avx2() -> Option<Self> {
        #[cfg(target_arch = "x86_64")]
        {
            avx2_microkernel::kernel()
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            None
        }
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    /// Pack a block of B into NR-wide panels laid out `[panel][p][NR]`, padding with +0.0.
    #[allow(clippy::too_many_arguments)]
    pub fn pack_b(&self, b: &[f16], k: usize, n0: usize, nc: usize, p0: usize, kc: usize, dst: &mut [f32]) {
        assert!(p0 + kc <= k && (n0 + nc) * k <= b.len(), "pack_b reads outside B");
        assert!(dst.len() >= nc.div_ceil(NR) * NR * kc, "pack_b scratch too small");
        // SAFETY: both bounds are checked above, and a kernel is only built (see `avx2`) after
        // the CPU reported every feature its functions are compiled for.
        unsafe { (self.pack_b)(b, k, n0, nc, p0, kc, dst) }
    }
}

#[derive(Clone, Copy)]
struct OutCells(*mut f32);
unsafe impl Send for OutCells {}
unsafe impl Sync for OutCells {}

/// `C[m, n] = A[m, k] @ B[n, k]^T` with the given microkernel. `scratch` grows to at most
/// `threads * WORKER_SCRATCH_FLOATS` values, whatever M, N and K are.
#[allow(clippy::too_many_arguments)]
pub fn gemm_blocked(
    kernel: Microkernel,
    m: usize,
    n: usize,
    k: usize,
    a: &[f32],
    b: &[f16],
    scratch: &mut Vec<f32>,
    c: &mut [f32],
) {
    assert!(a.len() >= m * k && b.len() >= n * k && c.len() >= m * n, "gemm_blocked shape");
    if m == 0 || n == 0 || k == 0 {
        c[..m * n].fill(0.0);
        return;
    }
    let threads = rayon::current_num_threads().max(1);
    let (width, chunks) = column_chunks(n, threads);
    let workers = threads.min(chunks);
    let need = workers * WORKER_SCRATCH_FLOATS;
    if scratch.len() < need {
        scratch.resize(need, 0.0);
    }
    let job = Job { kernel, m, n, k, a, b, out: OutCells(c.as_mut_ptr()) };
    let next = AtomicUsize::new(0);
    scratch[..need].par_chunks_mut(WORKER_SCRATCH_FLOATS).for_each(|slot| {
        let off = slot.as_ptr().align_offset(64).min(ALIGN_PAD);
        let (b_panels, rest) = slot[off..].split_at_mut(KC * NC);
        let a_panels = &mut rest[..MC * KC];
        loop {
            let t = next.fetch_add(1, Ordering::Relaxed);
            if t >= chunks {
                break;
            }
            job.run_chunk(t * width, width.min(n - t * width), b_panels, a_panels);
        }
    });
}

/// `(width, count)` of the column chunks for `n` columns on `threads` threads. The width is a
/// multiple of NR and at most NC, and the count is rounded up to a multiple of the thread
/// count when that keeps chunks at least NR wide, so N=1024 or N=5248 keep every thread busy.
/// Each cell is computed the same way whatever chunk it lands in, so this never changes bits.
pub fn column_chunks(n: usize, threads: usize) -> (usize, usize) {
    let threads = threads.max(1);
    let even = n.div_ceil(NC).div_ceil(threads) * threads;
    let width = n.div_ceil(even).div_ceil(NR).max(1) * NR;
    (width, n.div_ceil(width))
}

/// Where one tile sits in C and how much of it is real.
struct TileAt {
    row: usize,
    col: usize,
    rows: usize,
    cols: usize,
}

struct Job<'a> {
    kernel: Microkernel,
    m: usize,
    n: usize,
    k: usize,
    a: &'a [f32],
    b: &'a [f16],
    out: OutCells,
}

impl Job<'_> {
    /// All of columns `jc..jc + nc` of C. Chunks never share a column, so no two workers
    /// write the same cell.
    fn run_chunk(&self, jc: usize, nc: usize, b_panels: &mut [f32], a_panels: &mut [f32]) {
        let panels = nc.div_ceil(NR);
        for pc in (0..self.k).step_by(KC) {
            let kc = KC.min(self.k - pc);
            let bp = &mut b_panels[..panels * NR * kc];
            self.kernel.pack_b(self.b, self.k, jc, nc, pc, kc, bp);
            for ic in (0..self.m).step_by(MC) {
                let mc = MC.min(self.m - ic);
                let row_tiles = mc.div_ceil(MR);
                let ap = &mut a_panels[..row_tiles * MR * kc];
                panel_packing::pack_a(self.a, self.k, ic, mc, pc, kc, ap);
                for jr in 0..panels {
                    let b_panel = &bp[jr * NR * kc..(jr + 1) * NR * kc];
                    let cols = NR.min(nc - jr * NR);
                    for ir in 0..row_tiles {
                        let a_panel = &ap[ir * MR * kc..(ir + 1) * MR * kc];
                        let rows = MR.min(mc - ir * MR);
                        let at = TileAt { row: ic + ir * MR, col: jc + jr * NR, rows, cols };
                        self.tile(a_panel, b_panel, kc, &at, pc > 0);
                    }
                }
            }
        }
    }

    /// One 6x16 tile. A full tile goes straight to C; an edge tile goes through a stack
    /// buffer, so the microkernel never touches a cell outside the real output.
    fn tile(&self, a_panel: &[f32], b_panel: &[f32], kc: usize, at: &TileAt, accumulate: bool) {
        assert!(a_panel.len() == MR * kc && b_panel.len() == NR * kc, "panel size");
        assert!(at.row + at.rows <= self.m && at.col + at.cols <= self.n, "tile outside C");
        // SAFETY: the asserts keep every touched cell inside the m x n output, the panels hold
        // exactly MR * kc and NR * kc values, and this chunk owns columns at.col..at.col + cols.
        unsafe {
            let c = self.out.0.add(at.row * self.n + at.col);
            if at.rows == MR && at.cols == NR {
                (self.kernel.tile)(kc, a_panel.as_ptr(), b_panel.as_ptr(), c, self.n, accumulate);
                return;
            }
            let mut buf = [0.0_f32; MR * NR];
            if accumulate {
                for r in 0..at.rows {
                    for j in 0..at.cols {
                        buf[r * NR + j] = *c.add(r * self.n + j);
                    }
                }
            }
            (self.kernel.tile)(kc, a_panel.as_ptr(), b_panel.as_ptr(), buf.as_mut_ptr(), NR, accumulate);
            for r in 0..at.rows {
                for j in 0..at.cols {
                    *c.add(r * self.n + j) = buf[r * NR + j];
                }
            }
        }
    }
}
