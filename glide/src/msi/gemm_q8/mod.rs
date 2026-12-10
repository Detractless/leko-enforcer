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
pub use layout::quantize_rows;

/// Output channels per weight panel.
pub const NR: usize = 16;
/// K values per scale block.
pub const KBLOCK: usize = 64;
/// Largest row count one tile call may take.
pub const MR_MAX: usize = 16;

/// Up to `MR_MAX` activation rows for one tile call. Rows at or past `rows` repeat the last row
/// and their results are never stored. `wide` is null unless the kernel wants i16 rows.
#[derive(Clone, Copy)]
pub struct RowTile {
    pub rows: usize,
    pub codes: [*const i8; MR_MAX],
    pub wide: [*const i16; MR_MAX],
    pub scales: [*const f32; MR_MAX],
}

/// A run of consecutive weight panels. Pointers are already offset to the first panel of the run.
/// Panel `p` of the run: codes at `p * 16 * k`, scales and colsums at `p * 16 * (k / 64)`.
#[derive(Clone, Copy)]
pub struct PanelRun {
    pub codes: *const i8,
    pub scales: *const f32,
    pub colsums: *const i32,
    pub panels: usize,
    pub k: usize,
    /// Only the plain avx2 kernel reads these: a K slab (blocks `kb0..kb0 + kbn`) of the panels
    /// widened to i16 and laid out as `codes` are, panel after panel, starting at block `kb0`;
    /// the run then holds one panel at a time. Null and `0..k / 64` for every other kernel.
    pub wide: *const i16,
    pub kb0: usize,
    pub kbn: usize,
}

/// Writes `out[r * ldc + p * 16 + j]` for `r < rows.rows`, `p < run.panels`, `j < 16`, and
/// nothing else.
pub type TileFn = unsafe fn(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize);

use kernel_choice::TileEntry;

/// Activation rows per work item, rounded up to a multiple of the tile height.
const MC: usize = 72;
/// Weight panel bytes per work item, sized to stay in L2 while the row tiles reuse them.
const PANEL_BUDGET: usize = 256 * 1024;
/// K blocks per widened slab: one panel slab is 8 KB of i16, so it stays in L1 while every row
/// tile of the item runs over it.
const SLAB_BLOCKS_MAX: usize = 16;
const SLAB_ELEMS: usize = SLAB_BLOCKS_MAX * KBLOCK * NR;
/// Row tiles one work item may hold on the widened path (tile height 5 or more).
const MAX_TILES: usize = 48;

#[repr(align(64))]
struct SlabScratch([std::mem::MaybeUninit<i16>; SLAB_ELEMS]);

struct Job<'a> {
    tile: TileFn,
    mr: usize,
    mc: usize,
    a: &'a Q8Rows<'a>,
    w: &'a Q8Matrix<'a>,
    wide: bool,
    widen: bool,
    slab: usize,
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
            codes: self.w.codes[p0 * NR * k..].as_ptr(),
            scales: self.w.scales[p0 * NR * nb..].as_ptr(),
            colsums: self.w.colsums[p0 * NR * nb..].as_ptr(),
            panels: p1 - p0,
            k,
            wide: std::ptr::null(),
            kb0: 0,
            kbn: nb,
        };
        if self.widen {
            self.item_widened(&run, (r0, r1), p0);
        } else {
            for r in (r0..r1).step_by(self.mr) {
                let tile = self.row_tile(r, r1);
                // SAFETY: the kernel is detected (checked in `gemm_q8_f32`); every pointer covers
                // the row, panel run and output extents asserted there; items write disjoint regions.
                unsafe { (self.tile)(&tile, &run, self.out.add(r * self.w.n + p0 * NR), self.w.n) };
            }
        }
    }

    /// The tile of rows `r..` (at most `mr`, none at or past `end`).
    fn row_tile(&self, r: usize, end: usize) -> RowTile {
        let (k, nb) = (self.w.k, self.w.nb());
        let rows = self.mr.min(end - r);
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
            if self.wide {
                tile.wide[i] = self.a.wide[row * k..].as_ptr();
            }
        }
        tile
    }

    /// The avx2 path: for each K slab and panel of the chunk, widen that slab of the panel once
    /// into an L1-sized stack scratch, then run every row tile of the item over it. The f32 block
    /// accumulators persist in the output rows between slabs.
    #[inline(never)]
    fn item_widened(&self, run: &PanelRun, (r0, r1): (usize, usize), p0: usize) {
        let (k, nb, n) = (self.w.k, self.w.nb(), self.w.n);
        let tiles = (r1 - r0).div_ceil(self.mr);
        assert!(tiles <= MAX_TILES, "too many row tiles in one widened item");
        let mut list = [std::mem::MaybeUninit::<RowTile>::uninit(); MAX_TILES];
        for (t, slot) in list.iter_mut().enumerate().take(tiles) {
            slot.write(self.row_tile(r0 + t * self.mr, r1));
        }
        let mut scratch = SlabScratch([std::mem::MaybeUninit::uninit(); SLAB_ELEMS]);
        let dst = scratch.0.as_mut_ptr().cast::<i16>();
        let slab = self.slab;
        for kb0 in (0..nb).step_by(slab) {
            let kbn = slab.min(nb - kb0);
            for p in 0..run.panels {
                // SAFETY: the avx2 kernel is detected; the slab lies inside panel `p` of the chunk
                // (`kbn * 1024` bytes) and the scratch holds a full slab.
                unsafe { x86_avx2::widen_codes(run.codes.add(p * NR * k + kb0 * KBLOCK * NR), dst, kbn * KBLOCK * NR) };
                // SAFETY: pointers stay inside panel `p`.
                let one = PanelRun {
                    codes: run.codes,
                    scales: unsafe { run.scales.add(p * NR * nb) },
                    colsums: unsafe { run.colsums.add(p * NR * nb) },
                    panels: 1,
                    k,
                    wide: dst,
                    kb0,
                    kbn,
                };
                for (t, slot) in list.iter().enumerate().take(tiles) {
                    // SAFETY: slots below `tiles` were written above; the kernel is detected and
                    // the extents were asserted in `gemm_q8_f32`; items write disjoint regions.
                    unsafe {
                        let r = r0 + t * self.mr;
                        (self.tile)(slot.assume_init_ref(), &one, self.out.add(r * n + (p0 + p) * NR), n)
                    };
                }
            }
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
    assert!(!wide || a.wide.len() >= a.m * a.k, "q8 wide rows are too short");
    if a.m == 0 {
        return;
    }
    let widen = kernel.widens_weights();
    let (mr, tile) = (entry.mr.clamp(1, MR_MAX), entry.tile.expect("checked above"));
    let mc = mr * kernel.item_rows().max(MC.min(1)).div_ceil(mr);
    let panels = w.n / NR;
    let row_blocks = a.m.div_ceil(mc);
    let workers = rayon::current_num_threads().max(1);
    let by_cache = (PANEL_BUDGET / (NR * w.k)).max(1);
    // Enough chunks that chunks x row blocks gives every worker about two items.
    let want_chunks = (2 * workers).div_ceil(row_blocks).max(1);
    let chunk = by_cache.min(panels.div_ceil(want_chunks)).max(1);
    let items = panels.div_ceil(chunk) * row_blocks;
    let job = Job { tile, mr, mc, a, w, wide, widen, slab: kernel.slab_blocks(), out: c.as_mut_ptr(), chunk, panels, row_blocks };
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
