//! Probe-only 256-bit VNNI tiles. The 256-bit tile shipped before ran 6 dot-product chains
//! (6 rows x 8 channels) and walked every panel twice, once per 8-channel half. The paired tiles
//! here run both halves at once: 6 rows x 16 channels, 12 chains, one activation broadcast feeds
//! two `vpdpbusd`. All return the portable bits.
//!
//! Each tile exists twice: `vex` needs AVX-VNNI (the shipped feature set), `evex` is the same
//! code under AVX-512 VL + VNNI so the 256-bit shape can also be timed on AVX-512 servers that
//! lack AVX-VNNI (a stand-in only: it has 32 registers, the VEX tile has 16).
//!
//! * `shipped_halves`: a copy of the tile shipped before, the base of its feature set.
//! * `paired_halves`: both halves at once, flip xor still in the loop.
//! * `scratch_paired_halves`: both halves at once, rows flipped once per 16 K blocks into an
//!   aligned stack buffer, block sums start at `-128 * colsum`.

use crate::msi::gemm_q8::KBLOCK;

/// Rows per tile call.
pub const MR: usize = 6;
const FLIP: i32 = 0x8080_8080_u32 as i32;
/// K blocks per scratch segment: 6 rows x 16 blocks x 64 codes are 6 KB.
const SEG: usize = 16;

#[repr(C, align(64))]
struct RowScratch([u8; MR * SEG * KBLOCK]);

macro_rules! half_tiles {
    ($set:ident, $features:literal, $dp:ident) => {
        pub mod $set {
            use std::arch::x86_64::*;
            use std::mem::MaybeUninit;

            use super::{RowScratch, FLIP, MR, SEG};
            use crate::msi::gemm_q8::{PanelRun, RowTile, KBLOCK, NR};

            /// # Safety
            /// The CPU must support the enabled features; pointers as in `TileFn`.
            #[target_feature(enable = $features)]
            pub unsafe fn shipped_halves(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
                let (nb, flip) = (run.k / KBLOCK, _mm256_set1_epi32(FLIP));
                for p in 0..run.panels {
                    for half in 0..2 {
                        let mut acc = [_mm256_setzero_ps(); MR];
                        for b in 0..nb {
                            let at = (p * nb + b) * NR + half * 8;
                            let w = run.codes.add(p * NR * run.k + b * KBLOCK * NR + half * 32);
                            let mut sum = [_mm256_setzero_si256(); MR];
                            for g in 0..KBLOCK / 4 {
                                let wv = _mm256_loadu_si256(w.add(g * 64).cast());
                                for r in 0..MR {
                                    let a4 = rows.codes[r].add(b * KBLOCK + g * 4).cast::<i32>().read_unaligned();
                                    let a = _mm256_xor_si256(_mm256_set1_epi32(a4), flip);
                                    sum[r] = $dp(sum[r], a, wv);
                                }
                            }
                            let fix = _mm256_slli_epi32::<7>(_mm256_loadu_si256(run.colsums.add(at).cast()));
                            let sw = _mm256_loadu_ps(run.scales.add(at));
                            for r in 0..MR {
                                let f = _mm256_cvtepi32_ps(_mm256_sub_epi32(sum[r], fix));
                                let s = _mm256_mul_ps(_mm256_set1_ps(*rows.scales[r].add(b)), sw);
                                acc[r] = _mm256_fmadd_ps(f, s, acc[r]);
                            }
                        }
                        for r in 0..rows.rows.min(MR) {
                            _mm256_storeu_ps(out.add(r * ldc + p * NR + half * 8), acc[r]);
                        }
                    }
                }
            }

            /// # Safety
            /// The CPU must support the enabled features; pointers as in `TileFn`.
            #[target_feature(enable = $features)]
            pub unsafe fn paired_halves(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
                let (nb, flip) = (run.k / KBLOCK, _mm256_set1_epi32(FLIP));
                for p in 0..run.panels {
                    let mut acc = [[_mm256_setzero_ps(); 2]; MR];
                    for b in 0..nb {
                        let at = (p * nb + b) * NR;
                        let w = run.codes.add(p * NR * run.k + b * KBLOCK * NR);
                        let mut sum = [[_mm256_setzero_si256(); 2]; MR];
                        for g in 0..KBLOCK / 4 {
                            let w0 = _mm256_loadu_si256(w.add(g * 64).cast());
                            let w1 = _mm256_loadu_si256(w.add(g * 64 + 32).cast());
                            for r in 0..MR {
                                let a4 = rows.codes[r].add(b * KBLOCK + g * 4).cast::<i32>().read_unaligned();
                                let a = _mm256_xor_si256(_mm256_set1_epi32(a4), flip);
                                sum[r][0] = $dp(sum[r][0], a, w0);
                                sum[r][1] = $dp(sum[r][1], a, w1);
                            }
                        }
                        for h in 0..2 {
                            let fix = _mm256_slli_epi32::<7>(_mm256_loadu_si256(run.colsums.add(at + h * 8).cast()));
                            let sw = _mm256_loadu_ps(run.scales.add(at + h * 8));
                            for r in 0..MR {
                                let f = _mm256_cvtepi32_ps(_mm256_sub_epi32(sum[r][h], fix));
                                let s = _mm256_mul_ps(_mm256_set1_ps(*rows.scales[r].add(b)), sw);
                                acc[r][h] = _mm256_fmadd_ps(f, s, acc[r][h]);
                            }
                        }
                    }
                    for r in 0..rows.rows.min(MR) {
                        _mm256_storeu_ps(out.add(r * ldc + p * NR), acc[r][0]);
                        _mm256_storeu_ps(out.add(r * ldc + p * NR + 8), acc[r][1]);
                    }
                }
            }

            /// # Safety
            /// The CPU must support the enabled features; pointers as in `TileFn`.
            #[target_feature(enable = $features)]
            pub unsafe fn scratch_paired_halves(rows: &RowTile, run: &PanelRun, out: *mut f32, ldc: usize) {
                let (nb, flip, live) = (run.k / KBLOCK, _mm256_set1_epi32(FLIP), rows.rows.min(MR));
                let mut buf = MaybeUninit::<RowScratch>::uninit();
                let au = buf.as_mut_ptr().cast::<u8>();
                for s0 in (0..nb).step_by(SEG) {
                    let sb = SEG.min(nb - s0);
                    for r in 0..MR {
                        for i in 0..2 * sb {
                            let v = _mm256_loadu_si256(rows.codes[r].add(s0 * KBLOCK + i * 32).cast());
                            _mm256_store_si256(au.add(r * SEG * KBLOCK + i * 32).cast(), _mm256_xor_si256(v, flip));
                        }
                    }
                    for p in 0..run.panels {
                        let mut acc = [[_mm256_setzero_ps(); 2]; MR];
                        if s0 > 0 {
                            for r in 0..live {
                                acc[r][0] = _mm256_loadu_ps(out.add(r * ldc + p * NR));
                                acc[r][1] = _mm256_loadu_ps(out.add(r * ldc + p * NR + 8));
                            }
                        }
                        for i in 0..sb {
                            let at = (p * nb + s0 + i) * NR;
                            let w = run.codes.add(p * NR * run.k + (s0 + i) * KBLOCK * NR);
                            let zero = _mm256_setzero_si256();
                            let fix0 = _mm256_slli_epi32::<7>(_mm256_loadu_si256(run.colsums.add(at).cast()));
                            let fix1 = _mm256_slli_epi32::<7>(_mm256_loadu_si256(run.colsums.add(at + 8).cast()));
                            let mut sum = [[_mm256_sub_epi32(zero, fix0), _mm256_sub_epi32(zero, fix1)]; MR];
                            for g in 0..KBLOCK / 4 {
                                let w0 = _mm256_loadu_si256(w.add(g * 64).cast());
                                let w1 = _mm256_loadu_si256(w.add(g * 64 + 32).cast());
                                for r in 0..MR {
                                    let a = _mm256_set1_epi32(au.add((r * SEG + i) * KBLOCK + g * 4).cast::<i32>().read());
                                    sum[r][0] = $dp(sum[r][0], a, w0);
                                    sum[r][1] = $dp(sum[r][1], a, w1);
                                }
                            }
                            for h in 0..2 {
                                let sw = _mm256_loadu_ps(run.scales.add(at + h * 8));
                                for r in 0..MR {
                                    let s = _mm256_mul_ps(_mm256_set1_ps(*rows.scales[r].add(s0 + i)), sw);
                                    acc[r][h] = _mm256_fmadd_ps(_mm256_cvtepi32_ps(sum[r][h]), s, acc[r][h]);
                                }
                            }
                        }
                        for r in 0..live {
                            _mm256_storeu_ps(out.add(r * ldc + p * NR), acc[r][0]);
                            _mm256_storeu_ps(out.add(r * ldc + p * NR + 8), acc[r][1]);
                        }
                    }
                }
            }
        }
    };
}

half_tiles!(vex, "avx2,fma,avxvnni", _mm256_dpbusd_avx_epi32);
half_tiles!(evex, "avx512f,avx512bw,avx512vl,avx512vnni", _mm256_dpbusd_epi32);

pub fn detected_vex() -> bool {
    use std::arch::is_x86_feature_detected as has;
    has!("avx2") && has!("fma") && has!("avxvnni")
}
