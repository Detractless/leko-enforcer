//! Exact AVX2 + FMA block tile. Weights are widened with `_mm256_cvtepi8_epi16` and multiplied by
//! the pre-widened i16 activation rows with `_mm256_madd_epi16`: every product pair sum stays far
//! inside i32, and no `maddubs` form (which saturates) is used anywhere.
//!
//! Per 64-K block and 8 channels, two `madd` accumulators hold pair sums (ch0 k01, ch0 k23, ch1
//! k01, ...). `hadd` adds the pairs and leaves channels in the order [0 1 4 5 | 2 3 6 7]; that
//! order is kept for the f32 accumulators (the weight scales are permuted once per block) and
//! undone once per row at the store. Same accumulation contract as `portable`.

use super::kernel_choice::{Q8Kernel, TileEntry};
use super::TileFn;
#[cfg(target_arch = "x86_64")]
use super::{PanelRun, RowTile, KBLOCK, NR};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

/// Rows per tile: 12 madd sums, 2 widened weight vectors, the broadcast activation and one madd
/// result make all 16 ymm registers at 6 rows. The f32 block accumulators live in the output rows.
const MR: usize = 6;

#[cfg(target_arch = "x86_64")]
const TILE: Option<TileFn> = Some(tile);
#[cfg(not(target_arch = "x86_64"))]
const TILE: Option<TileFn> = None;

pub const ENTRY: TileEntry =
    TileEntry { kernel: Q8Kernel::Avx2, mr: MR, ready: true, detected, tile: TILE };

#[cfg(target_arch = "x86_64")]
pub fn detected() -> bool {
    use std::arch::is_x86_feature_detected as has;
    has!("avx2") && has!("fma")
}

#[cfg(not(target_arch = "x86_64"))]
pub fn detected() -> bool {
    false
}

/// One row of one 4-K group: broadcast the row's 4 activations, madd with both widened weight
/// vectors (ymm12, ymm13) and fold into sums `$s0`, `$s1`. `$first` writes instead of adding.
macro_rules! row {
    ($a:literal, $off:literal, $s0:literal, $s1:literal, add) => {
        concat!(
            "vpbroadcastq ymm14, qword ptr [{", $a, "}+", $off, "]\n",
            "vpmaddwd ymm15, ymm12, ymm14\nvpaddd ymm", $s0, ", ymm", $s0, ", ymm15\n",
            "vpmaddwd ymm15, ymm13, ymm14\nvpaddd ymm", $s1, ", ymm", $s1, ", ymm15\n"
        )
    };
    ($a:literal, $off:literal, $s0:literal, $s1:literal, set) => {
        concat!(
            "vpbroadcastq ymm14, qword ptr [{", $a, "}+", $off, "]\n",
            "vpmaddwd ymm", $s0, ", ymm12, ymm14\nvpmaddwd ymm", $s1, ", ymm13, ymm14\n"
        )
    };
}

/// One 4-K group for all six rows. `$w` and `$w16` are the weight offsets, `$o` the activation
/// byte offset, `$mode` is `set` for group 0 and `add` after.
macro_rules! group {
    ($w:literal, $w16:literal, $o:literal, $mode:ident) => {
        concat!(
            "vpmovsxbw ymm12, xmmword ptr [{w}+", $w, "]\nvpmovsxbw ymm13, xmmword ptr [{w}+", $w16, "]\n",
            row!("a0", $o, "0", "1", $mode),
            row!("a1", $o, "2", "3", $mode),
            row!("a2", $o, "4", "5", $mode),
            row!("a3", $o, "6", "7", $mode),
            row!("a4", $o, "8", "9", $mode),
            row!("a5", $o, "10", "11", $mode)
        )
    };
}

/// The sixteen 4-K groups of one 64-K block and 8 channels for six rows, as straight-line asm so
/// the 12 i32 sums, 2 weight vectors, the broadcast and one product use exactly the 16 ymm
/// registers and nothing spills (the compiler regroups unrolled add chains and spills them).
///
/// # Safety
/// The CPU must support `avx2`; `w` covers 16 groups of 64 bytes, each `wide[r]` 64 i16.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn sums(w: *const i8, wide: &[*const i16; MR]) -> [[__m256i; 2]; MR] {
    let (s0, s1, s2, s3, s4, s5, s6, s7, s8, s9, s10, s11);
    std::arch::asm!(
        group!(0, 16, 0, set), group!(64, 80, 8, add), group!(128, 144, 16, add), group!(192, 208, 24, add),
        group!(256, 272, 32, add), group!(320, 336, 40, add), group!(384, 400, 48, add), group!(448, 464, 56, add),
        group!(512, 528, 64, add), group!(576, 592, 72, add), group!(640, 656, 80, add), group!(704, 720, 88, add),
        group!(768, 784, 96, add), group!(832, 848, 104, add), group!(896, 912, 112, add), group!(960, 976, 120, add),
        w = in(reg) w,
        a0 = in(reg) wide[0], a1 = in(reg) wide[1], a2 = in(reg) wide[2],
        a3 = in(reg) wide[3], a4 = in(reg) wide[4], a5 = in(reg) wide[5],
        out("ymm0") s0, out("ymm1") s1, out("ymm2") s2, out("ymm3") s3, out("ymm4") s4, out("ymm5") s5,
        out("ymm6") s6, out("ymm7") s7, out("ymm8") s8, out("ymm9") s9, out("ymm10") s10, out("ymm11") s11,
        out("ymm12") _, out("ymm13") _, out("ymm14") _, out("ymm15") _,
        options(nostack, pure, readonly, preserves_flags)
    );
    [[s0, s1], [s2, s3], [s4, s5], [s6, s7], [s8, s9], [s10, s11]]
}

/// One 64-K block of 8 channels for `MR` rows: the i32 sums fold into the f32 accumulators held in
/// `dst` (zero start when `FIRST`, channel order restored when `LAST`). Rows past the real rows
/// point `dst` at a scratch block, so no branch is needed.
///
/// # Safety
/// As `sums`; each `scales[r]` is one f32, each `dst[r]` 8 f32.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn block<const FIRST: bool, const LAST: bool>(
    w: *const i8,
    wide: &[*const i16; MR],
    scales: &[*const f32; MR],
    dst: &[*mut f32; MR],
    sw: __m256,
    order: __m256i,
) {
    let sum = sums(w, wide);
    for r in 0..MR {
        let prev = if FIRST { _mm256_setzero_ps() } else { _mm256_loadu_ps(dst[r]) };
        let f = _mm256_cvtepi32_ps(_mm256_hadd_epi32(sum[r][0], sum[r][1]));
        let s = _mm256_mul_ps(_mm256_set1_ps(*scales[r]), sw);
        let mut v = _mm256_fmadd_ps(f, s, prev);
        if LAST {
            v = _mm256_permutevar8x32_ps(v, order);
        }
        _mm256_storeu_ps(dst[r], v);
    }
}

/// # Safety
/// The CPU must support `avx2,fma`; pointers as in `TileFn`; `rows.wide` must be non-null.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn tile(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let nb = run.k / KBLOCK;
    // The order hadd leaves; the swap 2 <-> 4, 3 <-> 5 is its own inverse.
    let order = _mm256_setr_epi32(0, 1, 4, 5, 2, 3, 6, 7);
    let mut scratch = [0.0f32; 8];
    for p in 0..run.panels {
        for half in 0..2 {
            let col = p * NR + half * 8;
            let dst: [*mut f32; MR] =
                std::array::from_fn(|r| if r < rows.rows { out.add(r * ldc + col) } else { scratch.as_mut_ptr() });
            for b in 0..nb {
                let w = run.codes.add(p * NR * run.k + b * KBLOCK * NR + half * 32);
                let wide: [*const i16; MR] = std::array::from_fn(|r| rows.wide[r].add(b * KBLOCK));
                let scales: [*const f32; MR] = std::array::from_fn(|r| rows.scales[r].add(b));
                let sw = _mm256_permutevar8x32_ps(_mm256_loadu_ps(run.scales.add((p * nb + b) * NR + half * 8)), order);
                match (b == 0, b + 1 == nb) {
                    (true, true) => block::<true, true>(w, &wide, &scales, &dst, sw, order),
                    (true, false) => block::<true, false>(w, &wide, &scales, &dst, sw, order),
                    (false, true) => block::<false, true>(w, &wide, &scales, &dst, sw, order),
                    (false, false) => block::<false, false>(w, &wide, &scales, &dst, sw, order),
                }
            }
        }
    }
}
