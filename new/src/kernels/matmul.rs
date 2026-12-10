// Batched matrix product, both operands in the arena. One row (m = 1) times a matrix whose rows are contiguous runs straight over
// the matrix with nothing packed: each column its own sum over k in order from 0.0, the bits of the tile's one-row product (in the
// `fma` build on aarch64 fused and split in two sums over k, as the tile's matvec there). Any other shape: b packed, then the tile.
use core::slice::from_raw_parts_mut as view_mut;

use crate::gemm::{self, Row};
use crate::ops::Matmul;
use crate::simd::{F32x4, FUSED};

// two sums per column where the adds are fused (the `fma` build on aarch64), so a chain of them does not wait on itself
const SPLIT: bool = FUSED && cfg!(target_arch = "aarch64");

// columns j0 .. j0 + 4 C of one row times b: out[j] = sum over k of x[k] * b[k][j]
#[inline(always)]
unsafe fn columns<const C: usize>(x: Row, b: *const f32, ldb: usize, k: usize, out: *mut f32) {
    let mut acc = [F32x4::splat(0.0); C];
    let mut odd = [F32x4::splat(0.0); C];
    let mut kk = 0;
    while SPLIT && kk + 2 <= k {
        let (x0, x1) = (F32x4::splat(*x.p.offset(kk as isize * x.s)), F32x4::splat(*x.p.offset((kk + 1) as isize * x.s)));
        let (b0, b1) = (b.add(kk * ldb), b.add((kk + 1) * ldb));
        for c in 0..C {
            acc[c] = x0.mul_add(F32x4::load(b0.add(4 * c)), acc[c]);
            odd[c] = x1.mul_add(F32x4::load(b1.add(4 * c)), odd[c]);
        }
        kk += 2;
    }
    while kk < k {
        let x0 = F32x4::splat(*x.p.offset(kk as isize * x.s));
        let b0 = b.add(kk * ldb);
        for c in 0..C {
            acc[c] = x0.mul_add(F32x4::load(b0.add(4 * c)), acc[c]);
        }
        kk += 1;
    }
    for c in 0..C {
        let v = if SPLIT { acc[c].add(odd[c]) } else { acc[c] };
        v.store(out.add(4 * c));
    }
}

// Safety: x readable over k, b over k rows of n at ldb apart, out writable over n and apart from both.
pub(super) unsafe fn row(x: Row, b: *const f32, ldb: usize, k: usize, n: usize, out: *mut f32) {
    if n < 4 {
        // lanes past n are zeros; odd k steps in their own sum where `columns` splits
        let (mut acc, mut odd) = (F32x4::splat(0.0), F32x4::splat(0.0));
        let mut lanes = [0f32; 4];
        for kk in 0..k {
            core::ptr::copy_nonoverlapping(b.add(kk * ldb), lanes.as_mut_ptr(), n);
            let (xv, bv) = (F32x4::splat(*x.p.offset(kk as isize * x.s)), F32x4::load(lanes.as_ptr()));
            if SPLIT && kk % 2 == 1 {
                odd = xv.mul_add(bv, odd);
            } else {
                acc = xv.mul_add(bv, acc);
            }
        }
        if SPLIT {
            acc = acc.add(odd);
        }
        acc.store(lanes.as_mut_ptr());
        core::ptr::copy_nonoverlapping(lanes.as_ptr(), out, n);
        return;
    }
    let mut j = 0;
    while j < n {
        let rest = n - j;
        // the widest block the rest asks for; one that would pass the end moves back over columns already done (the same sums)
        let c = if n >= 32 && rest > 16 {
            8
        } else if n >= 16 && rest > 8 {
            4
        } else if n >= 8 && rest > 4 {
            2
        } else {
            1
        };
        let j0 = j.min(n - 4 * c);
        match c {
            8 => columns::<8>(x, b.add(j0), ldb, k, out.add(j0)),
            4 => columns::<4>(x, b.add(j0), ldb, k, out.add(j0)),
            2 => columns::<2>(x, b.add(j0), ldb, k, out.add(j0)),
            _ => columns::<1>(x, b.add(j0), ldb, k, out.add(j0)),
        }
        j = j0 + 4 * c;
    }
}

// one product of the batch: x = [offset, row stride, element stride], y the same for b, o = [offset, row stride]
unsafe fn product(a: *mut f32, x: [usize; 3], y: [usize; 3], o: [usize; 2], [m, k, n]: [usize; 3], scratch: usize) {
    if m == 1 && y[2] == 1 {
        return row(Row { p: a.add(x[0]), s: x[2] as isize }, a.add(y[0]), y[1], k, n, a.add(o[0]));
    }
    let panels = n.div_ceil(gemm::PANEL);
    let packed = view_mut(a.add(scratch), panels * gemm::PANEL * k);
    for q in 0..panels {
        for kk in 0..k {
            for l in 0..gemm::PANEL {
                let j = q * gemm::PANEL + l;
                packed[(q * k + kk) * gemm::PANEL + l] = if j < n { *a.add(y[0] + kk * y[1] + j * y[2]) } else { 0.0 };
            }
        }
    }
    let rows = gemm::Rows { rows: |i: usize| Row { p: a.add(x[0] + i * x[1]), s: x[2] as isize }, k };
    gemm::run_into(&rows, m, packed, k, n, gemm::Grid { p: a.add(o[0]), row: o[1] as isize, col: 1 });
}

pub(super) unsafe fn matmul(a: *mut f32, mm: &Matmul, t: usize) {
    let (x, y, o) = (&mm.a, &mm.b, &mm.out);
    let dims = [mm.m.at(t), mm.k.at(t), mm.n.at(t)];
    for b0 in 0..mm.batch[0] {
        for b1 in 0..mm.batch[1] {
            let (xa, yb, ob) = (x[0] + b0 * x[1] + b1 * x[2], y[0] + b0 * y[1] + b1 * y[2], o[0] + b0 * o[1] + b1 * o[2]);
            product(a, [xa, x[3], x[4]], [yb, y[3], y[4]], [ob, o[3]], dims, mm.scratch);
        }
    }
}

#[cfg(test)]
mod tests;
