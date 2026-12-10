//! The work-item driver of `gemm_q8_f32` with its knobs open, for the speed probe: any tile, rows
//! per item, weight codes per item, an optional per-item panel widening and either wide row
//! layout. With the shipped tile and knobs it does the same work as the shipped driver.

use std::sync::atomic::{AtomicUsize, Ordering};

use rayon::prelude::*;

use super::row_quantizers::Quant;
use crate::msi::gemm_q8::layout::{Q8Matrix, Q8Rows};
use crate::msi::gemm_q8::{PanelRun, RowTile, TileFn, WidenFn, MR_MAX, NR, WIDE_K_MAX, WIDE_ROWS};

/// One probe lane: a tile with its driver knobs and the quantizer that fills its rows.
#[derive(Clone, Copy)]
pub struct Lane {
    pub name: &'static str,
    pub tile: TileFn,
    /// Rows per tile call.
    pub mr: usize,
    /// Rows per work item (rounded up to whole tiles).
    pub mc: usize,
    /// Weight codes per work item.
    pub chunk_codes: usize,
    pub widen: Option<WidenFn>,
    /// `Quant::Shipped` rows are interleaved 8-row groups, the others plain rows.
    pub quant: Quant,
    /// `Some(s)`: the wide rows and the widened panels start `s` i16 past a 64-byte boundary
    /// (0 is cache-line aligned, 8 splits every second 32-byte load). `None`: as allocated.
    pub skew: Option<usize>,
}

/// Stack room for one work item's widened panels, cache-line aligned, with room to skew.
#[repr(C, align(64))]
struct PanelScratch([i16; NR * WIDE_K_MAX + SKEW_ROOM]);

/// Spare i16 a skewed buffer needs: one cache line.
pub const SKEW_ROOM: usize = 32;

/// The `len` long part of `buf` that starts `skew` i16 past a 64-byte boundary (`None`: its start).
pub fn skewed(buf: &mut [i16], len: usize, skew: Option<usize>) -> &mut [i16] {
    let Some(skew) = skew else { return &mut buf[..len] };
    let at = (buf.as_ptr().align_offset(64) + skew) % SKEW_ROOM;
    &mut buf[at..at + len]
}

struct Job<'a> {
    lane: &'a Lane,
    mc: usize,
    a: &'a Q8Rows<'a>,
    w: &'a Q8Matrix<'a>,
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
        match self.lane.widen {
            Some(widen) => self.item_widened(widen, run, p0, r0, r1),
            None => self.rows(&run, p0, r0, r1),
        }
    }

    #[inline(never)]
    fn item_widened(&self, widen: WidenFn, mut run: PanelRun, p0: usize, r0: usize, r1: usize) {
        let mut buf = std::mem::MaybeUninit::<PanelScratch>::uninit();
        // SAFETY: the skew is under `SKEW_ROOM` and `gemm_through` sized the chunk to fit the
        // rest of `buf`; the CPU runs the lane.
        let dst = unsafe { buf.as_mut_ptr().cast::<i16>().add(self.lane.skew.unwrap_or(0)) };
        unsafe { widen(run.codes, run.k, run.panels, dst) };
        run.wpairs = dst;
        self.rows(&run, p0, r0, r1);
    }

    fn rows(&self, run: &PanelRun, p0: usize, r0: usize, r1: usize) {
        let (k, nb, n, mr) = (self.w.k, self.w.nb(), self.w.n, self.lane.mr);
        for r in (r0..r1).step_by(mr) {
            let rows = mr.min(r1 - r);
            let mut tile = RowTile {
                rows,
                codes: [std::ptr::null(); MR_MAX],
                wide: [std::ptr::null(); MR_MAX],
                scales: [std::ptr::null(); MR_MAX],
            };
            for i in 0..MR_MAX {
                let row = r + i.min(rows - 1);
                tile.codes[i] = self.a.codes[row * k..].as_ptr();
                tile.scales[i] = self.a.scales[row * nb..].as_ptr();
                if self.lane.quant != Quant::Shipped {
                    tile.wide[i] = self.a.wide[row * k..].as_ptr();
                }
            }
            if self.lane.quant == Quant::Shipped {
                for g in 0..rows.div_ceil(WIDE_ROWS) {
                    tile.wide[g] = self.a.wide[(r / WIDE_ROWS + g) * WIDE_ROWS * k..].as_ptr();
                }
            }
            // SAFETY: the pointers cover the extents asserted in `gemm_through`; items write
            // disjoint regions; the CPU runs the lane (checked by the caller).
            unsafe { (self.lane.tile)(&tile, run, self.out.add(r * n + p0 * NR), n) };
        }
    }
}

/// `C = A @ W^T` through `lane`. The caller checks the CPU runs the lane's tile.
pub fn gemm_through(lane: &Lane, a: &Q8Rows, w: &Q8Matrix, c: &mut [f32]) {
    assert!(w.sizes_match() && a.k == w.k && c.len() >= a.m * w.n, "lane {} shape", lane.name);
    assert!(lane.mr >= 1 && lane.mr <= MR_MAX && a.m > 0 && lane.skew.is_none_or(|s| s < SKEW_ROOM));
    let grouped = lane.quant == Quant::Shipped;
    assert!(!grouped || lane.mr % WIDE_ROWS == 0, "grouped rows need whole 8-row groups");
    let mc = lane.mr * lane.mc.div_ceil(lane.mr);
    let panels = w.n / NR;
    let row_blocks = a.m.div_ceil(mc);
    let workers = rayon::current_num_threads().max(1);
    let by_cache = (lane.chunk_codes / (NR * w.k)).max(1);
    let want_chunks = (2 * workers).div_ceil(row_blocks).max(1);
    let chunk = by_cache.min(panels.div_ceil(want_chunks)).max(1);
    assert!(lane.widen.is_none() || chunk * w.k <= WIDE_K_MAX, "lane {} chunk does not fit the stack buffer", lane.name);
    let items = panels.div_ceil(chunk) * row_blocks;
    let job = Job { lane, mc, a, w, out: c.as_mut_ptr(), chunk, panels, row_blocks };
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
