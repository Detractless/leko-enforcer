//! 8-lane safe-Rust attention for one (batch, head) pair, with no `unsafe`. The fixed 8-wide
//! loops let LLVM emit NEON on aarch64 and SSE on x86_64 without a `-C target-cpu` flag.
//!
//! Query rows go in blocks of `ROWS`, so each K and V row loaded serves every row in the block.
//! Per row the math is the one-row loop's, bit for bit: 8 running sums per dot added pairwise,
//! the shared exp with the row maximum subtracted (padded keys get `-inf`, so exactly 0), and
//! the weighted V rows added in key order. A key outside a row's window gets weight 0 and adds
//! nothing. A padded query row gets all-zero weights, so its output stays 0.

use super::exp_erf_poly::{exp_shift_sum, LANES};
use super::HeadView;

/// Query rows per block; the block's queries sit side by side, one row per vector lane.
pub(super) const ROWS: usize = 4;
/// Largest head size whose query block fits the stack buffer (head_dim / LANES groups).
const MAX_GROUPS: usize = 32;
/// Output columns per pass of the weighted V sum: 4 rows of 16 sums stay in registers.
const COLS: usize = 2 * LANES;

/// A block needs `ROWS` rows of weights. They live in `scores` when it holds `ROWS * seq_len`
/// values (see `head_scratch_len`), so nothing is allocated; otherwise once per pair. Only
/// entries the block writes first are ever read, so stale values in `scores` never matter.
pub(super) fn attend_head(view: &HeadView, out: &mut [f32], scores: &mut [f32]) {
    let n = view.seq_len();
    let mut owned = Vec::new();
    let weights = if scores.len() >= ROWS * n {
        &mut scores[..ROWS * n]
    } else {
        owned.resize(ROWS * n, 0.0_f32);
        &mut owned[..]
    };
    let groups = view.head_dim / LANES;
    let mut stack_block = [[[0.0_f32; ROWS]; LANES]; MAX_GROUPS];
    let mut heap_block = Vec::new();
    let q_block = if groups <= MAX_GROUPS {
        &mut stack_block[..groups]
    } else {
        heap_block.resize(groups, [[0.0_f32; ROWS]; LANES]);
        &mut heap_block[..]
    };
    for i0 in (0..n).step_by(ROWS) {
        let rows = ROWS.min(n - i0);
        let lo = view.key_range(i0).0;
        let hi = view.key_range(i0 + rows - 1).1;
        score_block(view, i0, rows, lo, hi, q_block, weights);
        for (r, w) in weights.chunks_exact_mut(n).take(rows).enumerate() {
            softmax_row(view, i0 + r, lo, hi, w);
        }
        weighted_sum_block(view, i0, rows, lo, hi, weights, out);
    }
}

/// Row `r` of the block gets `q(i0 + r) . k(j) * scale` at `w[r * n + j]` for `j` in `lo..hi`,
/// or `-inf` when key `j` is padded or outside that row's window. `q_block` gets the block's
/// queries transposed: `q_block[c][l][r]` is element `c * 8 + l` of row `r`.
fn score_block(
    view: &HeadView,
    i0: usize,
    rows: usize,
    lo: usize,
    hi: usize,
    q_block: &mut [[[f32; ROWS]; LANES]],
    w: &mut [f32],
) {
    let n = view.seq_len();
    let qs: [&[f32]; ROWS] = std::array::from_fn(|r| view.q(i0 + r.min(rows - 1)));
    for (c, qc) in q_block.iter_mut().enumerate() {
        for (l, ql) in qc.iter_mut().enumerate() {
            for (r, q) in qs.iter().enumerate() {
                ql[r] = q[c * LANES + l];
            }
        }
    }
    let ranges: [(usize, usize); ROWS] = std::array::from_fn(|r| view.key_range(i0 + r.min(rows - 1)));
    for j in lo..hi {
        let dots = if view.mask[j] == 0 { [f32::NEG_INFINITY; ROWS] } else { dot_rows(q_block, &qs, view.k(j)) };
        for (r, &(j0, j1)) in ranges.iter().enumerate().take(rows) {
            let inside = j0 <= j && j < j1 && view.mask[j] != 0;
            w[r * n + j] = if inside { dots[r] * view.scale } else { f32::NEG_INFINITY };
        }
    }
}

/// Turns one row's scores on `lo..hi` into softmax weights: the shared exp over the row's own
/// window with its maximum subtracted, times one over the sum; 0 outside the window. A padded
/// query row gets all zeros.
fn softmax_row(view: &HeadView, i: usize, lo: usize, hi: usize, w: &mut [f32]) {
    if view.mask[i] == 0 {
        w[lo..hi].fill(0.0);
        return;
    }
    let (j0, j1) = view.key_range(i);
    let row = &mut w[j0..j1];
    let max_s = row.iter().fold(f32::NEG_INFINITY, |m, &s| m.max(s));
    // Key i is never padded here, so the row maximum gives exp(0) = 1 and the sum is >= 1.
    let inv_sum = 1.0 / exp_shift_sum(row, max_s);
    for e in row.iter_mut() {
        *e *= inv_sum;
    }
    w[lo..j0].fill(0.0);
    w[j1..hi].fill(0.0);
}

/// `out` row `i0 + r` += `w[r * n + j] * v(j)` for `j` in `lo..hi`, in key order, `COLS` columns
/// at a time with the sums kept in registers.
fn weighted_sum_block(
    view: &HeadView,
    i0: usize,
    rows: usize,
    lo: usize,
    hi: usize,
    w: &[f32],
    out: &mut [f32],
) {
    let (n, hd) = (view.seq_len(), view.head_dim);
    let block = &mut out[i0 * hd..(i0 + rows) * hd];
    let mut col = 0;
    while col + COLS <= hd {
        let mut acc = [[0.0_f32; COLS]; ROWS];
        for (r, a) in acc.iter_mut().enumerate().take(rows) {
            a.copy_from_slice(&block[r * hd + col..r * hd + col + COLS]);
        }
        for j in lo..hi {
            let v: &[f32; COLS] = view.v(j)[col..col + COLS].try_into().expect("COLS columns");
            for (r, a) in acc.iter_mut().enumerate() {
                let wr = w[r * n + j];
                for c in 0..COLS {
                    a[c] += wr * v[c];
                }
            }
        }
        for (r, a) in acc.iter().enumerate().take(rows) {
            block[r * hd + col..r * hd + col + COLS].copy_from_slice(a);
        }
        col += COLS;
    }
    for r in 0..rows {
        for j in lo..hi {
            let wr = w[r * n + j];
            for (o, &x) in block[r * hd + col..(r + 1) * hd].iter_mut().zip(&view.v(j)[col..]) {
                *o += wr * x;
            }
        }
    }
}

/// `q . k` for every row of the block. Per row: 8 lane sums over the chunks in order, added
/// pairwise at the end, then the scalar tail; the order of one 8-lane dot. The rows ride in
/// the vector lanes, so the four dots end in one vector with no per-dot horizontal add.
#[inline(always)]
fn dot_rows(q_block: &[[[f32; ROWS]; LANES]], qs: &[&[f32]; ROWS], k: &[f32]) -> [f32; ROWS] {
    let (k_chunks, k_tail) = k.as_chunks::<LANES>();
    assert_eq!(q_block.len(), k_chunks.len(), "q and k lengths differ");
    let mut acc = [[0.0_f32; ROWS]; LANES];
    for (qc, kc) in q_block.iter().zip(k_chunks) {
        for l in 0..LANES {
            for r in 0..ROWS {
                acc[l][r] += qc[l][r] * kc[l];
            }
        }
    }
    let mut sums = [0.0_f32; ROWS];
    for (r, sum) in sums.iter_mut().enumerate() {
        let (a, b) = (acc[0][r] + acc[4][r], acc[1][r] + acc[5][r]);
        *sum = (a + b) + ((acc[2][r] + acc[6][r]) + (acc[3][r] + acc[7][r]));
    }
    let tail_at = k_chunks.len() * LANES;
    for (sum, q) in sums.iter_mut().zip(qs) {
        for (x, y) in q[tail_at..].iter().zip(k_tail) {
            *sum += x * y;
        }
    }
    sums
}
