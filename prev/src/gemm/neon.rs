// The aarch64 tiles: fused multiply-add (vfmaq), the four rows of a consecutive quad broadcast by lane, and a matvec that keeps two independent sums per column.
// Sums are fused, so they differ from the unfused path in the last bits (within 1e-5 on the models).
use core::arch::aarch64::*;

use super::{Row, PANEL, SEGS};
use crate::simd::F32x4;

const _: () = assert!(core::mem::size_of::<F32x4>() == core::mem::size_of::<float32x4_t>());

// a * b + c with one rounding
#[inline(always)]
pub fn fma4(a: F32x4, b: F32x4, c: F32x4) -> F32x4 {
    // F32x4 is one float32x4_t
    unsafe { core::mem::transmute(vfmaq_f32(core::mem::transmute(c), core::mem::transmute(a), core::mem::transmute(b))) }
}

type Acc<const R: usize, const P: usize> = [[[float32x4_t; 2]; P]; R];

// R rows by P panels: acc[r][p][h] holds columns 8p + 4h .. 8p + 4h + 3
#[inline(always)]
unsafe fn tile<const R: usize, const P: usize>(k: usize, rows: &[Row; R], b: [*const f32; P], acc: &mut Acc<R, P>) {
    for kk in 0..k {
        let mut bv = [[vdupq_n_f32(0.0); 2]; P];
        for p in 0..P {
            for h in 0..2 {
                bv[p][h] = vld1q_f32(b[p].add(kk * PANEL + 4 * h));
            }
        }
        for r in 0..R {
            let a = vld1q_dup_f32(rows[r].p.offset(kk as isize * rows[r].s));
            for p in 0..P {
                for h in 0..2 {
                    acc[r][p][h] = vfmaq_f32(acc[r][p][h], bv[p][h], a);
                }
            }
        }
    }
}

// one row: two k steps at a time into two sets of sums, so a chain of fused adds does not wait on itself
#[inline(always)]
unsafe fn tile1<const P: usize>(k: usize, row: Row, b: [*const f32; P], acc: &mut Acc<1, P>) {
    let mut odd = [[vdupq_n_f32(0.0); 2]; P];
    let mut kk = 0;
    while kk + 2 <= k {
        let a0 = vld1q_dup_f32(row.p.offset(kk as isize * row.s));
        let a1 = vld1q_dup_f32(row.p.offset((kk + 1) as isize * row.s));
        for p in 0..P {
            for h in 0..2 {
                acc[0][p][h] = vfmaq_f32(acc[0][p][h], vld1q_f32(b[p].add(kk * PANEL + 4 * h)), a0);
                odd[p][h] = vfmaq_f32(odd[p][h], vld1q_f32(b[p].add((kk + 1) * PANEL + 4 * h)), a1);
            }
        }
        kk += 2;
    }
    if kk < k {
        let a0 = vld1q_dup_f32(row.p.offset(kk as isize * row.s));
        for p in 0..P {
            for h in 0..2 {
                acc[0][p][h] = vfmaq_f32(acc[0][p][h], vld1q_f32(b[p].add(kk * PANEL + 4 * h)), a0);
            }
        }
    }
    for p in 0..P {
        for h in 0..2 {
            acc[0][p][h] = vaddq_f32(acc[0][p][h], odd[p][h]);
        }
    }
}

// four rows that are four consecutive elements: one load for the four, each lane the multiplier of a fused add
#[inline(always)]
unsafe fn tile4<const P: usize>(k: usize, row: Row, b: [*const f32; P], acc: &mut Acc<4, P>) {
    for kk in 0..k {
        let a = vld1q_f32(row.p.offset(kk as isize * row.s));
        for p in 0..P {
            for h in 0..2 {
                let bv = vld1q_f32(b[p].add(kk * PANEL + 4 * h));
                acc[0][p][h] = vfmaq_laneq_f32::<0>(acc[0][p][h], bv, a);
                acc[1][p][h] = vfmaq_laneq_f32::<1>(acc[1][p][h], bv, a);
                acc[2][p][h] = vfmaq_laneq_f32::<2>(acc[2][p][h], bv, a);
                acc[3][p][h] = vfmaq_laneq_f32::<3>(acc[3][p][h], bv, a);
            }
        }
    }
}

#[inline(always)]
pub unsafe fn panels<const R: usize, const P: usize>(segs: &[(usize, usize, [Row; R])], i0: usize, q0: usize, b: *const f32, k: usize, n: usize, out: &mut impl FnMut(usize, usize, f32)) {
    debug_assert!(segs.len() <= SEGS);
    let mut acc = [[[vdupq_n_f32(0.0); 2]; P]; R];
    for (k0, len, rows) in segs {
        if *len == 0 {
            continue;
        }
        let mut bp = [b; P];
        for (p, x) in bp.iter_mut().enumerate() {
            *x = b.add(((q0 + p) * k + k0) * PANEL);
        }
        if R == 1 {
            tile1::<P>(*len, rows[0], bp, &mut *(&mut acc as *mut Acc<R, P> as *mut Acc<1, P>));
        } else if R == 4 && (1..4).all(|r| rows[r].p == rows[0].p.wrapping_add(r) && rows[r].s == rows[0].s) {
            tile4::<P>(*len, rows[0], bp, &mut *(&mut acc as *mut Acc<R, P> as *mut Acc<4, P>));
        } else {
            tile::<R, P>(*len, rows, bp, &mut acc);
        }
    }
    let mut lanes = [0f32; 4];
    for r in 0..R {
        for p in 0..P {
            for h in 0..2 {
                vst1q_f32(lanes.as_mut_ptr(), acc[r][p][h]);
                for (l, &x) in lanes.iter().enumerate() {
                    let j = (q0 + p) * PANEL + 4 * h + l;
                    if j < n {
                        out(i0 + r, j, x);
                    }
                }
            }
        }
    }
}
