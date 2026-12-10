//! W8A8 GEMM with 64-K block scales: `C[m][n] = A[m][k] @ W[n][k]^T`. Each 64-K block is an exact
//! i32 sum, scaled by `sa * sw` and fused into an f32 accumulator in block order (the contract in
//! `portable`), so every kernel returns the same bits. The weights are pre-packed
//! panels (see `layout`), read in place. Work items are (row block, panel chunk) pairs taken from
//! one atomic counter, and each item writes only its own block of C.

mod arm_dotprod;
pub mod kernel_choice;
pub mod layout;
mod portable;
mod x86_avx2;
mod x86_vnni;

use std::sync::atomic::{AtomicUsize, Ordering};

use rayon::prelude::*;

pub use kernel_choice::{active_q8_kernel, entry_for, is_runnable, q8_forced_off, Q8Kernel};
pub use layout::{q8b_sections, BlockMatrixBuf, Q8Matrix, Q8Rows, Q8bSections};
pub use layout::{quantize_rows, wide_len, widen_group, widen_rows, WIDE_ROWS};

/// Output channels per weight panel.
pub const NR: usize = 16;
/// K values per scale block.
pub const KBLOCK: usize = 64;
/// Largest row count one tile call may take.
pub const MR_MAX: usize = 16;
/// Largest K the plain AVX2 kernel takes (its widened weight panels live in a fixed stack buffer).
pub const WIDE_K_MAX: usize = 8192;

/// Up to `MR_MAX` activation rows for one tile call. Rows at or past `rows` repeat the last row
/// and their results are never stored. `wide` is all null unless the kernel wants i16 rows; then
/// `wide[g]` points at 8-row group `g` of the interleaved layout (see `layout::widen_group`),
/// for as many groups as `rows` needs (the tile starts on a multiple of 8 rows).
#[derive(Clone, Copy)]
pub struct RowTile {
    pub rows: usize,
    pub codes: [*const i8; MR_MAX],
    pub wide: [*const i16; MR_MAX],
    pub scales: [*const f32; MR_MAX],
}

/// A run of consecutive weight panels. Pointers are already offset to the first panel of the run.
/// Panel `p` of the run: codes at `p * 16 * k`, scales and colsums at `p * 16 * (k / 64)`.
/// `wpairs` is null unless the kernel wants widened panels; then panel `p` is at `p * 16 * k`
/// i16 values in the pair layout of `x86_avx2::widen_panels`.
#[derive(Clone, Copy)]
pub struct PanelRun {
    pub wpairs: *const i16,
    pub codes: *const i8,
    pub scales: *const f32,
    pub colsums: *const i32,
    pub panels: usize,
    pub k: usize,
}

/// Writes `out[r * ldc + p * 16 + j]` for `r < rows.rows`, `p < run.panels`, `j < 16`, and
/// nothing else.
pub type TileFn = unsafe fn(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize);

use kernel_choice::TileEntry;

/// Activation rows per work item, rounded up to a multiple of the tile height.
const MC: usize = 72;
/// Weight panel bytes per work item, sized to stay in L2 while the row tiles reuse them.
const PANEL_BUDGET: usize = 256 * 1024;

/// Widens a run of weight panels into i16 pairs (the plain AVX2 kernel): `panels * 16 * k` codes
/// in, as many i16 values out.
pub type WidenFn = unsafe fn(codes: *const i8, k: usize, panels: usize, dst: *mut i16);

struct Job<'a> {
    tile: TileFn,
    mr: usize,
    mc: usize,
    a: &'a Q8Rows<'a>,
    w: &'a Q8Matrix<'a>,
    wide: bool,
    widen: Option<WidenFn>,
    out: *mut f32,
    chunk: usize,
    panels: usize,
    row_blocks: usize,
}

// SAFETY: `out` is written at disjoint (row block, panel chunk) regions only.
unsafe impl Sync for Job<'_> {}

impl Job<'_> {
    fn item(&self, index: usize) {
        let (k, nb) = (self.w.k, self.w.nb());
        let (chunk, block) = (index / self.row_blocks, index % self.row_blocks);
        let (p0, p1) = (chunk * self.chunk, ((chunk + 1) * self.chunk).min(self.panels));
        let (r0, r1) = (block * self.mc, ((block + 1) * self.mc).min(self.a.m));
        let run = PanelRun {
            wpairs: std::ptr::null(),
            codes: self.w.codes[p0 * NR * k..].as_ptr(),
            scales: self.w.scales[p0 * NR * nb..].as_ptr(),
            colsums: self.w.colsums[p0 * NR * nb..].as_ptr(),
            panels: p1 - p0,
            k,
        };
        match self.widen {
            Some(widen) => self.item_widened(widen, run, p0, r0, r1),
            None => self.rows(&run, p0, r0, r1),
        }
    }

    /// The row loop with the item's weight panels widened once into a stack buffer.
    #[inline(never)]
    fn item_widened(&self, widen: WidenFn, mut run: PanelRun, p0: usize, r0: usize, r1: usize) {
        let mut buf = std::mem::MaybeUninit::<[i16; NR * WIDE_K_MAX]>::uninit();
        let dst = buf.as_mut_ptr().cast::<i16>();
        // SAFETY: the chunk was sized in `gemm_q8_f32` so `panels * 16 * k` values fit in `buf`;
        // the kernel is detected; the panel run covers `panels` panels of `k` codes.
        unsafe { widen(run.codes, run.k, run.panels, dst) };
        run.wpairs = dst;
        self.rows(&run, p0, r0, r1);
    }

    fn rows(&self, run: &PanelRun, p0: usize, r0: usize, r1: usize) {
        let (k, nb, n) = (self.w.k, self.w.nb(), self.w.n);
        for r in (r0..r1).step_by(self.mr) {
            let rows = self.mr.min(r1 - r);
            let mut tile = RowTile {
                rows,
                codes: [std::ptr::null(); MR_MAX],
                wide: [std::ptr::null(); MR_MAX],
                scales: [std::ptr::null(); MR_MAX],
            };
            for i in 0..MR_MAX {
                // Missing rows repeat the last real row; their results are never stored.
                let row = r + i.min(rows - 1);
                tile.codes[i] = self.a.codes[row * k..].as_ptr();
                tile.scales[i] = self.a.scales[row * nb..].as_ptr();
            }
            if self.wide {
                // Tiles start on multiples of 8 rows (mr is 16, row blocks are whole tiles).
                for g in 0..rows.div_ceil(WIDE_ROWS) {
                    tile.wide[g] = self.a.wide[(r / WIDE_ROWS + g) * WIDE_ROWS * k..].as_ptr();
                }
            }
            // SAFETY: the kernel is detected (checked in `gemm_q8_f32`); every pointer covers the
            // row, panel run and output extents asserted there; items write disjoint regions.
            unsafe { (self.tile)(&tile, run, self.out.add(r * n + p0 * NR), n) };
        }
    }
}

/// `C = A @ W^T` in f32 through `kernel`. `c` holds `a.m * w.n` values.
pub fn gemm_q8_f32(kernel: Q8Kernel, a: &Q8Rows, w: &Q8Matrix, c: &mut [f32]) {
    assert!(w.sizes_match(), "q8 matrix parts do not match n and k");
    assert_eq!(a.k, w.k, "activation rows and weights disagree on K");
    assert!(c.len() >= a.m * w.n, "gemm_q8_f32 output shape");
    let nb = w.k / KBLOCK;
    assert!(a.codes.len() >= a.m * a.k && a.scales.len() >= a.m * nb, "q8 activation rows are too short");
    let entry: &TileEntry = entry_for(kernel).unwrap_or_else(|| panic!("no q8 entry {}", kernel.name()));
    assert!(entry.tile.is_some() && (entry.detected)(), "q8 kernel {} cannot run here", kernel.name());
    let wide = kernel.wants_wide_rows();
    assert!(!wide || a.wide.len() >= wide_len(a.m, a.k), "q8 wide rows are too short");
    assert!(!wide || (a.k <= WIDE_K_MAX && MR_MAX % WIDE_ROWS == 0), "q8 wide kernel takes K <= {WIDE_K_MAX}");
    if a.m == 0 {
        return;
    }
    let (mr, tile) = (entry.mr.clamp(1, MR_MAX), entry.tile.expect("checked above"));
    assert!(!wide || mr % WIDE_ROWS == 0, "the wide q8 kernel needs whole 8-row groups");
    let mc = mr * MC.div_ceil(mr);
    let panels = w.n / NR;
    let row_blocks = a.m.div_ceil(mc);
    let workers = rayon::current_num_threads().max(1);
    // Widened panels are 2 bytes per code and must fit the stack buffer.
    let by_cache = if wide { PANEL_BUDGET / (2 * NR * w.k) } else { PANEL_BUDGET / (NR * w.k) }.max(1);
    // Enough chunks that chunks x row blocks gives every worker about two items.
    let want_chunks = (2 * workers).div_ceil(row_blocks).max(1);
    let chunk = by_cache.min(panels.div_ceil(want_chunks)).max(1);
    let items = panels.div_ceil(chunk) * row_blocks;
    assert!(wide || entry.widen.is_none(), "widened panels need the wide row layout");
    let job = Job { tile, mr, mc, a, w, wide, widen: entry.widen, out: c.as_mut_ptr(), chunk, panels, row_blocks };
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
