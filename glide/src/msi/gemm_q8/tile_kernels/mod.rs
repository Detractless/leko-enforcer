//! The q8 tile kernels and their registry. Every kernel computes the same f32 bits (see the
//! accumulation contract in `portable`), so a tile can be swapped for another without changing
//! any output. Each kernel file owns its `detected()` and its `ENTRY`.

pub mod arm_dotprod;
pub mod arm_sme;
pub mod portable;
pub mod x86_avx2;
pub mod x86_vnni;

use super::kernel_choice::Q8Kernel;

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
}

/// Writes `out[r * ldc + p * 16 + j]` for `r < rows.rows`, `p < run.panels`, `j < 16`, and
/// nothing else.
pub type TileFn = unsafe fn(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize);

/// One registered kernel. `ready` says the auto choice may pick it; the tests run every entry
/// that has a tile and is detected, ready or not.
pub struct TileEntry {
    pub kernel: Q8Kernel,
    pub mr: usize,
    pub ready: bool,
    pub detected: fn() -> bool,
    pub tile: Option<TileFn>,
}

/// Every kernel for this CPU architecture, in priority order.
pub fn entries() -> &'static [TileEntry] {
    #[cfg(target_arch = "aarch64")]
    static ENTRIES: [TileEntry; 3] = [arm_sme::ENTRY, arm_dotprod::ENTRY, portable::ENTRY];
    #[cfg(target_arch = "x86_64")]
    static ENTRIES: [TileEntry; 4] =
        [x86_vnni::AVX512_VNNI, x86_vnni::AVX_VNNI, x86_avx2::ENTRY, portable::ENTRY];
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    static ENTRIES: [TileEntry; 1] = [portable::ENTRY];
    &ENTRIES
}
