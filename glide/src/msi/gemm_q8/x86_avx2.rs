//! Exact AVX2 + FMA block tile. The driver first widens a chunk of weight panels to i16 once per
//! work item (`widen_panels`), laid out per K pair as two ymm of 8 channels x 2 K (channel order
//! natural). The tile then broadcasts one activation K pair from the pre-widened i16 row and one
//! `_mm256_madd_epi16` gives 8 channel i32 sums directly: no weight conversion, no hadd and no
//! permute in the hot loop. Every product pair sum stays far inside i32, and no `maddubs` form
//! (which saturates) is used anywhere. Block sums for 6 rows x 16 channels live in 12 ymm; the f32
//! accumulators live in the (L1-hot) output tile. Same accumulation contract as `portable`.

use super::kernel_choice::{Q8Kernel, TileEntry};
use super::TileFn;
#[cfg(target_arch = "x86_64")]
use super::{PanelRun, RowTile, KBLOCK, NR};
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

/// Rows per tile: per row 2 madd sums, plus 2 weight vectors and the broadcast activation, make
/// 15 of the 16 ymm registers at 6 rows.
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
    has!("avx2") && has!("fma") || cfg!(test) && raw_cpuid_has_avx2_fma()
}

/// Test builds only: Rosetta runs AVX2 but leaves OSXSAVE unset, so feature detection says no.
#[cfg(all(target_arch = "x86_64", test))]
fn raw_cpuid_has_avx2_fma() -> bool {
    // SAFETY: cpuid exists on every x86_64 CPU.
    let (l1, l7) = unsafe { (std::arch::x86_64::__cpuid(1), std::arch::x86_64::__cpuid_count(7, 0)) };
    l1.ecx & (1 << 28) != 0 && l1.ecx & (1 << 12) != 0 && l7.ebx & (1 << 5) != 0
}

#[cfg(all(target_arch = "x86_64", not(test)))]
fn raw_cpuid_has_avx2_fma() -> bool {
    false
}

#[cfg(not(target_arch = "x86_64"))]
pub fn detected() -> bool {
    false
}

/// Widens `panels` packed i8 panels (see `layout`) into `dst`: per panel, per 64-K block, per K
/// pair, 8 channels x 2 K i16 for channels 0..8 then for channels 8..16.
///
/// # Safety
/// The CPU must support `avx2`; `src` covers `panels * 16 * k` i8 and `dst` the same count of i16.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
pub unsafe fn widen_panels(src: *const i8, dst: *mut i16, panels: usize, k: usize) {
    let ext = |p: *const i8| _mm256_castsi256_ps(_mm256_cvtepi8_epi16(_mm_loadu_si128(p.cast())));
    for p in 0..panels {
        for b in 0..k / KBLOCK {
            let s = src.add(p * NR * k + b * KBLOCK * NR);
            let d = dst.add(p * NR * k + b * KBLOCK * NR);
            for g in 0..KBLOCK / 4 {
                for half in 0..2 {
                    let at = s.add(g * 64 + half * 32);
                    // Dwords of `a` / `c` are (channel, k pair); pick one k pair, fix channel order.
                    let (a, c) = (ext(at), ext(at.add(16)));
                    let t0 = _mm256_permute4x64_epi64::<0xD8>(_mm256_castps_si256(_mm256_shuffle_ps::<0x88>(a, c)));
                    let t1 = _mm256_permute4x64_epi64::<0xD8>(_mm256_castps_si256(_mm256_shuffle_ps::<0xDD>(a, c)));
                    let o = d.add((2 * g) * 32 + half * 16);
                    _mm256_storeu_si256(o.cast(), t0);
                    _mm256_storeu_si256(o.add(32).cast(), t1);
                }
            }
        }
    }
}

#[cfg(not(target_arch = "x86_64"))]
/// # Safety
/// Never called: only the x86_64 build selects this kernel.
pub unsafe fn widen_panels(_src: *const i8, _dst: *mut i16, _panels: usize, _k: usize) {
    unreachable!("the avx2 q8 kernel does not run on this architecture");
}

/// One K pair of the block sums: `s[r] += madd(w, broadcast(a[r][kp]))`; the first pair assigns.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn pair<const FIRST: bool>(s: &mut [[__m256i; 2]; MR], w: *const i16, a: &[*const i32; MR], kp: usize) {
    let w0 = _mm256_loadu_si256(w.add(kp * 32).cast());
    let w1 = _mm256_loadu_si256(w.add(kp * 32 + 16).cast());
    for r in 0..MR {
        let x = _mm256_set1_epi32(a[r].add(kp).read_unaligned());
        let (m0, m1) = (_mm256_madd_epi16(w0, x), _mm256_madd_epi16(w1, x));
        if FIRST {
            s[r] = [m0, m1];
        } else {
            s[r][0] = _mm256_add_epi32(s[r][0], m0);
            s[r][1] = _mm256_add_epi32(s[r][1], m1);
        }
    }
}

/// # Safety
/// The CPU must support `avx2,fma`; pointers as in `TileFn`; `rows.wide` must be non-null and
/// `run.codes` must point at panels widened by `widen_panels`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn tile(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
    let nb = run.k / KBLOCK;
    let zero = _mm256_setzero_si256();
    for p in 0..run.panels {
        let wp = run.codes.cast::<i16>().add(p * NR * run.k);
        for b in run.first_block..run.first_block + run.blocks {
            let w = wp.add(b * KBLOCK * NR);
            let mut a = [std::ptr::null::<i32>(); MR];
            for r in 0..MR {
                a[r] = rows.wide[r].add(b * KBLOCK).cast();
            }
            let mut s = [[zero; 2]; MR];
            pair::<true>(&mut s, w, &a, 0);
            for kp in 1..KBLOCK / 2 {
                pair::<false>(&mut s, w, &a, kp);
            }
            let at = (p * nb + b) * NR;
            let (sw0, sw1) = (_mm256_loadu_ps(run.scales.add(at)), _mm256_loadu_ps(run.scales.add(at + 8)));
            for r in 0..rows.rows {
                let sa = _mm256_set1_ps(*rows.scales[r].add(b));
                let o = out.add(r * ldc + p * NR);
                let (c0, c1) = if b == 0 {
                    (_mm256_setzero_ps(), _mm256_setzero_ps())
                } else {
                    (_mm256_loadu_ps(o), _mm256_loadu_ps(o.add(8)))
                };
                let v0 = _mm256_fmadd_ps(_mm256_cvtepi32_ps(s[r][0]), _mm256_mul_ps(sa, sw0), c0);
                let v1 = _mm256_fmadd_ps(_mm256_cvtepi32_ps(s[r][1]), _mm256_mul_ps(sa, sw1), c1);
                _mm256_storeu_ps(o, v0);
                _mm256_storeu_ps(o.add(8), v1);
            }
        }
    }
}
