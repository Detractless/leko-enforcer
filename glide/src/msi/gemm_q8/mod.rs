//! W8A8 GEMM: `C[m][n] = A[m][k] @ W[n][k]^T` on i8 codes with exact i32 sums, then
//! `sum as f32 * a_scale * w_scale` in f32. The weights are pre-packed panels (see `layout`),
//! read in place with no run-time packing. Work items are (panel chunk, row block) pairs taken
//! from one atomic counter, and each item writes only its own block of C.

mod arm_dotprod;
mod kernel_choice;
pub mod layout;
mod portable;
mod x86_avx2;
mod x86_vnni;

use std::sync::atomic::{AtomicUsize, Ordering};

use rayon::prelude::*;

pub use kernel_choice::{
    active_q8_kernel, choose_q8_kernel, detected_q8_features, q8_kernel_supported, Q8Features, Q8Kernel,
    ALL_Q8_KERNELS,
};
pub use layout::{pack_matrix_f16, padded_k, padded_n, quantize_rows, OwnedQ8Matrix, Q8Matrix, Q8Rows};

use kernel_choice::{tile_fn, TileFn};
use layout::{MR, NR};

/// Activation rows per work item: 12 tiles, about 190 KB of codes at K = 2624.
const MC: usize = 72;
/// Weight panel bytes per work item, sized to stay in L2 while the row tiles reuse them.
const PANEL_BUDGET: usize = 256 * 1024;

/// Where the tile results go. Raw pointers so workers can share it; each item writes only its
/// own rows and columns.
#[derive(Clone, Copy)]
enum Sink {
    F32(*mut f32),
    I32(*mut i32),
}

struct Job<'a> {
    tile: TileFn,
    a: &'a Q8Rows<'a>,
    w: &'a Q8Matrix<'a>,
    wide: bool,
    sink: Sink,
    kp: usize,
    panels: usize,
    chunk: usize,
    row_blocks: usize,
}

// SAFETY: the sink pointers are written at disjoint (row block, panel chunk) regions only.
unsafe impl Sync for Job<'_> {}

impl Job<'_> {
    fn row_ptr(&self, row: usize) -> *const u8 {
        if self.wide {
            self.a.wide[row * self.kp..].as_ptr().cast()
        } else {
            self.a.codes[row * self.kp..].as_ptr().cast()
        }
    }

    fn item(&self, index: usize) {
        let (chunk, block) = (index / self.row_blocks, index % self.row_blocks);
        let (p0, p1) = (chunk * self.chunk, ((chunk + 1) * self.chunk).min(self.panels));
        let (r0, r1) = (block * MC, ((block + 1) * MC).min(self.a.m));
        let mut acc = [0i32; MR * NR];
        for p in p0..p1 {
            let panel = self.w.panels[p * NR * self.kp..].as_ptr();
            let colsum = self.w.colsums[p * NR..].as_ptr();
            let (col0, cols) = (p * NR, NR.min(self.w.n - p * NR));
            for r in (r0..r1).step_by(MR) {
                let rows = MR.min(r1 - r);
                // Missing rows repeat the last real row; their results are never stored.
                let ptrs: [*const u8; MR] = std::array::from_fn(|i| self.row_ptr(r + i.min(rows - 1)));
                // SAFETY: tile_fn checked the CPU features; every pointer covers kp codes or
                // 16 * kp panel bytes, as Q8Rows and Q8Matrix sizes were asserted in `run`.
                unsafe { (self.tile)(&ptrs, panel, self.kp, colsum, &mut acc) };
                self.store(r, rows, col0, cols, &acc);
            }
        }
    }

    fn store(&self, r: usize, rows: usize, col0: usize, cols: usize, acc: &[i32; MR * NR]) {
        let n = self.w.n;
        for i in 0..rows {
            let sums = &acc[i * NR..i * NR + cols];
            let at = (r + i) * n + col0;
            match self.sink {
                Sink::F32(c) => {
                    let a_scale = self.a.scales[r + i];
                    let w_scales = &self.w.scales[col0..col0 + cols];
                    // SAFETY: row r + i < m and columns col0..col0 + cols < n are inside C.
                    let out = unsafe { std::slice::from_raw_parts_mut(c.add(at), cols) };
                    for ((o, &s), &ws) in out.iter_mut().zip(sums).zip(w_scales) {
                        *o = s as f32 * a_scale * ws;
                    }
                }
                Sink::I32(c) => {
                    // SAFETY: as above.
                    let out = unsafe { std::slice::from_raw_parts_mut(c.add(at), cols) };
                    out.copy_from_slice(sums);
                }
            }
        }
    }
}

/// `C = A @ W^T` in f32 through `kernel`. `c` holds `a.m * w.n` values.
pub fn gemm_q8_f32(kernel: Q8Kernel, a: &Q8Rows, w: &Q8Matrix, c: &mut [f32]) {
    assert!(c.len() >= a.m * w.n, "gemm_q8_f32 output shape");
    run(kernel, a, w, Sink::F32(c.as_mut_ptr()));
}

/// The exact i32 sums of `A @ W^T` through `kernel`, with no scaling. For the parity tests.
pub fn gemm_q8_i32(kernel: Q8Kernel, a: &Q8Rows, w: &Q8Matrix, c: &mut [i32]) {
    assert!(c.len() >= a.m * w.n, "gemm_q8_i32 output shape");
    run(kernel, a, w, Sink::I32(c.as_mut_ptr()));
}

fn run(kernel: Q8Kernel, a: &Q8Rows, w: &Q8Matrix, sink: Sink) {
    let kp = w.kp();
    assert!(w.sizes_match(), "q8 matrix parts do not match n and k");
    assert_eq!(a.kp, kp, "activation rows and weights disagree on padded K");
    let wide = kernel.wants_wide_rows();
    let row_codes = if wide { a.wide.len() } else { a.codes.len() };
    assert!(row_codes >= a.m * kp && a.scales.len() >= a.m, "q8 activation rows are too short");
    let tile = tile_fn(kernel);
    if a.m == 0 || w.n == 0 {
        return;
    }
    let panels = padded_n(w.n) / NR;
    let row_blocks = a.m.div_ceil(MC);
    let workers = rayon::current_num_threads().max(1);
    let by_cache = (PANEL_BUDGET / (NR * kp).max(1)).max(1);
    // Enough chunks that chunks x row blocks gives every worker about two items.
    let want_chunks = (2 * workers).div_ceil(row_blocks).max(1);
    let chunk = by_cache.min(panels.div_ceil(want_chunks)).max(1);
    let items = panels.div_ceil(chunk) * row_blocks;
    let job = Job { tile, a, w, wide, sink, kp, panels, chunk, row_blocks };
    if items == 1 || workers == 1 {
        (0..items).for_each(|i| job.item(i));
        return;
    }
    let next = AtomicUsize::new(0);
    (0..workers.min(items)).into_par_iter().for_each(|_| loop {
        let i = next.fetch_add(1, Ordering::Relaxed);
        if i >= items {
            break;
        }
        job.item(i);
    });
}
