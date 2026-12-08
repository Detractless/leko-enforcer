//! Step 3 (M1): attention split over (batch, head) must equal the old batch-only split bit for bit.
//! Wave 1a: the local window is exact (AC-002), the SIMD kernels match the scalar one (AC-006), and
//! RoPE from a table gives the same bits as the per-token sin_cos it replaced.

use rayon::prelude::*;

use super::seeded;
use crate::msi::layers::{attention_bidirectional_with, rope_qkv_with_table, RopeTable};
use crate::msi::speed_ops::{active_ops_kernel, cpu_ops_features, OpsKernel, OPS_KERNEL_ENV};

/// Frozen copy of `attention_bidirectional` before step 3 (parallel over batch only).
#[allow(clippy::too_many_arguments)]
fn attention_batch_only(
    qkv: &[f32],
    mask: &[i64],
    _batch: usize,
    seq_len: usize,
    num_heads: usize,
    head_dim: usize,
    window_half: Option<usize>,
    out: &mut [f32],
) {
    let hidden = num_heads * head_dim;
    let scale = 1.0_f32 / (head_dim as f32).sqrt();

    out.par_chunks_exact_mut(seq_len * hidden)
        .enumerate()
        .for_each(|(b, b_out)| {
            let b_qkv = &qkv[b * seq_len * 3 * hidden..(b + 1) * seq_len * 3 * hidden];
            let b_mask = &mask[b * seq_len..(b + 1) * seq_len];
            let mut scores = vec![0.0_f32; seq_len];

            for i in 0..seq_len {
                let out_tok = &mut b_out[i * hidden..(i + 1) * hidden];
                if b_mask[i] == 0 {
                    out_tok.fill(0.0);
                    continue;
                }
                let (j_start, j_end) = match window_half {
                    Some(hw) => (i.saturating_sub(hw), (i + hw + 1).min(seq_len)),
                    None => (0, seq_len),
                };

                for h in 0..num_heads {
                    let q_vec = &b_qkv[i * 3 * hidden + h * head_dim..i * 3 * hidden + (h + 1) * head_dim];
                    let mut max_s = f32::NEG_INFINITY;
                    for j in j_start..j_end {
                        if b_mask[j] == 0 {
                            scores[j] = f32::NEG_INFINITY;
                            continue;
                        }
                        let k_base = j * 3 * hidden + hidden + h * head_dim;
                        let k_vec = &b_qkv[k_base..k_base + head_dim];
                        let mut dot = 0.0_f32;
                        for d in 0..head_dim {
                            dot += q_vec[d] * k_vec[d];
                        }
                        let s = dot * scale;
                        scores[j] = s;
                        if s > max_s {
                            max_s = s;
                        }
                    }

                    let mut sum_exp = 0.0_f32;
                    for j in j_start..j_end {
                        if b_mask[j] == 0 {
                            scores[j] = 0.0;
                        } else {
                            let e = (scores[j] - max_s).exp();
                            scores[j] = e;
                            sum_exp += e;
                        }
                    }
                    let inv_sum = if sum_exp > 0.0 { 1.0 / sum_exp } else { 0.0 };

                    let o_head = &mut out_tok[h * head_dim..(h + 1) * head_dim];
                    o_head.fill(0.0);
                    for j in j_start..j_end {
                        let w = scores[j] * inv_sum;
                        if w == 0.0 {
                            continue;
                        }
                        let v_base = j * 3 * hidden + 2 * hidden + h * head_dim;
                        let v_vec = &b_qkv[v_base..v_base + head_dim];
                        for d in 0..head_dim {
                            o_head[d] += w * v_vec[d];
                        }
                    }
                }
            }
        });
}

/// Left-padded mask: row `b` starts with `pads[b]` padding tokens.
fn left_padded_mask(seq_len: usize, pads: &[usize]) -> Vec<i64> {
    pads.iter()
        .flat_map(|&p| (0..seq_len).map(move |i| i64::from(i >= p)))
        .collect()
}

#[test]
fn attention_batch_head_split_is_bit_exact() {
    let (num_heads, head_dim) = (16, 64);
    let hidden = num_heads * head_dim;
    let mut cases = 0;
    for seq_len in [8, 64, 256] {
        for pads in [vec![0], vec![0, seq_len / 4, seq_len / 2]] {
            let batch = pads.len();
            let mask = left_padded_mask(seq_len, &pads);
            let qkv = seeded(batch * seq_len * 3 * hidden, (seq_len * 31 + batch) as u64, 2.0);
            for window in [Some(64), None] {
                let mut old = vec![f32::NAN; batch * seq_len * hidden];
                let mut new = vec![f32::NAN; batch * seq_len * hidden];
                attention_batch_only(&qkv, &mask, batch, seq_len, num_heads, head_dim, window, &mut old);
                attention_bidirectional_with(OpsKernel::Scalar, &qkv, &mask, batch, seq_len, num_heads, head_dim, window, &mut new);
                let diff = old.iter().zip(&new).filter(|(a, b)| a.to_bits() != b.to_bits()).count();
                let max_abs = old.iter().zip(&new).map(|(a, b)| (a - b).abs()).fold(0.0_f32, f32::max);
                assert_eq!(diff, 0, "seq {seq_len} batch {batch} window {window:?}: {diff} values differ, max-abs {max_abs}");
                cases += 1;
            }
        }
    }
    println!("attention_parity: {cases} cases, max-abs 0 (bit-identical)");
}

/// Value range of the test Q, K and V (the real model's are of this order after LayerNorm).
const QKV_SCALE: f32 = 1.0;

/// The SIMD kernels this CPU can run: `portable` always, `avx2_fma` when AVX2 and FMA are there.
fn simd_kernels() -> Vec<OpsKernel> {
    let (avx2, fma) = cpu_ops_features();
    let mut kernels = vec![OpsKernel::Portable];
    if cfg!(target_arch = "x86_64") && avx2 && fma {
        kernels.push(OpsKernel::Avx2Fma);
    }
    kernels
}

/// Full 0..seq_len attention in f64, written out here: key `j` counts only when it is not padding
/// and, on a local layer, `|i - j| <= window`. Padded query rows stay 0.
#[allow(clippy::too_many_arguments)]
fn full_masked_reference(
    qkv: &[f32],
    mask: &[i64],
    batch: usize,
    seq_len: usize,
    num_heads: usize,
    head_dim: usize,
    window: Option<usize>,
) -> Vec<f64> {
    let hidden = num_heads * head_dim;
    let scale = 1.0 / (head_dim as f64).sqrt();
    let mut out = vec![0.0_f64; batch * seq_len * hidden];
    let mut w = vec![0.0_f64; seq_len];
    for b in 0..batch {
        let at = |t: usize, part: usize, h: usize, d: usize| {
            f64::from(qkv[(b * seq_len + t) * 3 * hidden + part * hidden + h * head_dim + d])
        };
        for h in 0..num_heads {
            for i in (0..seq_len).filter(|&i| mask[b * seq_len + i] != 0) {
                let mut max_s = f64::NEG_INFINITY;
                for (j, s) in w.iter_mut().enumerate() {
                    let seen = mask[b * seq_len + j] != 0 && window.is_none_or(|hw| i.abs_diff(j) <= hw);
                    *s = if seen { (0..head_dim).map(|d| at(i, 0, h, d) * at(j, 1, h, d)).sum::<f64>() * scale } else { f64::NEG_INFINITY };
                    max_s = max_s.max(*s);
                }
                w.iter_mut().for_each(|s| *s = (*s - max_s).exp());
                let sum: f64 = w.iter().sum();
                let o = &mut out[(b * seq_len + i) * hidden + h * head_dim..][..head_dim];
                for (j, &wj) in w.iter().enumerate().filter(|(_, &wj)| wj != 0.0) {
                    for (d, od) in o.iter_mut().enumerate() {
                        *od += wj / sum * at(j, 2, h, d);
                    }
                }
            }
        }
    }
    out
}

fn worst_vs_f64(got: &[f32], want: &[f64], what: &str) -> f64 {
    assert!(got.iter().all(|v| v.is_finite()), "{what}: a value is not finite");
    got.iter().zip(want).map(|(&g, &w)| (f64::from(g) - w).abs()).fold(0.0, f64::max)
}

#[test]
fn local_window_attention_matches_full_masked_reference() {
    let (num_heads, head_dim, batch) = (4, 64, 3);
    let hidden = num_heads * head_dim;
    let mut kernels = vec![OpsKernel::Scalar];
    kernels.extend(simd_kernels());
    let mut worst = vec![0.0_f64; kernels.len()];
    for seq_len in [64, 320, 129, 130] {
        let mask = left_padded_mask(seq_len, &[0, 5, seq_len / 3]);
        let qkv = seeded(batch * seq_len * 3 * hidden, 700 + seq_len as u64, QKV_SCALE);
        let args = (&qkv[..], &mask[..], batch, seq_len, num_heads, head_dim);
        for window in [Some(64), None] {
            let want = full_masked_reference(args.0, args.1, batch, seq_len, num_heads, head_dim, window);
            for (k, &kernel) in kernels.iter().enumerate() {
                let mut got = vec![f32::NAN; want.len()];
                attention_bidirectional_with(kernel, args.0, args.1, batch, seq_len, num_heads, head_dim, window, &mut got);
                let what = format!("{} seq {seq_len} window {window:?}", kernel.name());
                let err = worst_vs_f64(&got, &want, &what);
                assert!(err <= 1e-6, "{what}: max-abs {err:.3e} vs the full masked reference");
                worst[k] = worst[k].max(err);
            }
        }
    }
    // The test can see an off-by-one window: at 129 tokens, 63 or 65 moves the output far past 1e-6.
    let (seq_len, mask) = (129, left_padded_mask(129, &[0, 5, 43]));
    let qkv = seeded(batch * seq_len * 3 * hidden, 829, QKV_SCALE);
    let exact = full_masked_reference(&qkv, &mask, batch, seq_len, num_heads, head_dim, Some(64));
    for off_by_one in [63, 65] {
        let other = full_masked_reference(&qkv, &mask, batch, seq_len, num_heads, head_dim, Some(off_by_one));
        let gap = exact.iter().zip(&other).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        assert!(gap > 1e-4, "window {off_by_one} is too close to 64 ({gap:.3e}) for this test to catch it");
    }
    for (kernel, err) in kernels.iter().zip(&worst) {
        println!("AC-002 {} max-abs vs full masked f64 reference: {err:.3e}", kernel.name());
    }
}

#[test]
fn simd_attention_matches_scalar_on_windows_padding_and_tails() {
    let kernels = simd_kernels();
    let x86_fast = kernels.contains(&OpsKernel::Avx2Fma);
    let forced_scalar = std::env::var(OPS_KERNEL_ENV).is_ok_and(|v| v.trim().eq_ignore_ascii_case("scalar"));
    if x86_fast && !forced_scalar {
        assert_eq!(active_ops_kernel(), OpsKernel::Avx2Fma, "this CPU has AVX2 and FMA but avx2_fma was not chosen");
    }
    let (mut cases, mut worst) = (0, vec![0.0_f32; kernels.len()]);
    // 64-wide heads (the model, and the AVX2 register-held PV path) and 20-wide heads (8 + 8 + 4 tail).
    for (num_heads, head_dim) in [(4, 64), (3, 20)] {
        let hidden = num_heads * head_dim;
        for seq_len in [1, 7, 64, 129, 130, 320, 558] {
            // Batches of 1 to 3; a fully padded row, one real token, and a padded key inside a window.
            for pads in [vec![0], vec![seq_len, seq_len / 2], vec![0, seq_len - 1, seq_len / 3]] {
                let batch = pads.len();
                let mask = left_padded_mask(seq_len, &pads);
                let n = batch * seq_len * hidden;
                // One extra value in front, so the slice is not 32-byte aligned.
                let buf = seeded(3 * n + 1, (seq_len * 7 + batch + head_dim) as u64, 2.0 * QKV_SCALE);
                let qkv = &buf[1..];
                for window in [Some(64), None] {
                    let mut want = vec![f32::NAN; n];
                    attention_bidirectional_with(OpsKernel::Scalar, qkv, &mask, batch, seq_len, num_heads, head_dim, window, &mut want);
                    for (k, &kernel) in kernels.iter().enumerate() {
                        let what = format!("{} {num_heads}x{head_dim} seq {seq_len} pads {pads:?} window {window:?}", kernel.name());
                        let mut got = vec![f32::NAN; n];
                        attention_bidirectional_with(kernel, qkv, &mask, batch, seq_len, num_heads, head_dim, window, &mut got);
                        for (t, (g, w)) in got.chunks_exact(hidden).zip(want.chunks_exact(hidden)).enumerate() {
                            assert!(g.iter().all(|v| v.is_finite()), "{what}: token {t} is not finite");
                            if mask[t] == 0 {
                                assert!(g.iter().all(|v| v.to_bits() == 0), "{what}: padded token {t} is not 0");
                            }
                            let err = g.iter().zip(w).map(|(a, b)| (a - b).abs()).fold(0.0_f32, f32::max);
                            assert!(err <= 1e-4, "{what}: token {t} max-abs {err:.3e} vs scalar");
                            worst[k] = worst[k].max(err);
                        }
                        cases += 1;
                    }
                }
            }
        }
    }
    for (kernel, err) in kernels.iter().zip(&worst) {
        println!("AC-006 {} vs scalar: {cases} cases, max-abs {err:.3e}", kernel.name());
    }
    if x86_fast {
        println!("X86_OPS_KERNEL_TESTED=avx2_fma");
    } else {
        println!("X86_OPS_KERNEL_TESTED=none (no x86_64 CPU with AVX2 and FMA here)");
    }
}

/// Frozen copy of the RoPE before wave 1a: `sin_cos` per token, Q/K, head and d.
fn rope_per_token(qkv: &mut [f32], num_heads: usize, head_dim: usize, pos_ids: &[i64], theta: f32) {
    let (hidden, half_d) = (num_heads * head_dim, head_dim / 2);
    let inv_freq: Vec<f32> =
        (0..half_d).map(|d| 1.0_f32 / theta.powf((2 * d) as f32 / head_dim as f32)).collect();
    for (row, &p) in qkv.chunks_exact_mut(3 * hidden).zip(pos_ids) {
        let pos = p as f32;
        for offset in [0, hidden] {
            for h in 0..num_heads {
                let head = &mut row[offset + h * head_dim..offset + (h + 1) * head_dim];
                for d in 0..half_d {
                    let (sin, cos) = (pos * inv_freq[d]).sin_cos();
                    let (x0, x1) = (head[d], head[d + half_d]);
                    head[d] = x0 * cos - x1 * sin;
                    head[d + half_d] = x1 * cos + x0 * sin;
                }
            }
        }
    }
}

/// Wave 1a: RoPE from a table built once per forward gives the same bits as the per-token
/// `sin_cos` it replaced, for two pages, repeated and far positions, and an odd head size; V and
/// position 0 stay as they were.
#[test]
fn rope_table_matches_per_token_sin_cos_bit_for_bit() {
    let pos_ids: Vec<i64> = (0..40).chain((0..40).map(|t| (t * 7) % 33)).chain([8191, 4000]).collect();
    for (num_heads, head_dim) in [(12, 64), (2, 7), (1, 2)] {
        let hidden = num_heads * head_dim;
        let qkv = seeded(pos_ids.len() * 3 * hidden, head_dim as u64 + 5, 2.0);
        for theta in [160_000.0_f32, 10_000.0] {
            let (mut table, mut per_token) = (qkv.clone(), qkv.clone());
            let rope = RopeTable::new(&pos_ids, head_dim, theta);
            rope_qkv_with_table(&mut table, num_heads, head_dim, &pos_ids, &rope);
            rope_per_token(&mut per_token, num_heads, head_dim, &pos_ids, theta);
            let same = table.iter().zip(&per_token).all(|(a, b)| a.to_bits() == b.to_bits());
            assert!(same, "heads {num_heads} head_dim {head_dim} theta {theta}");
            let rows = table.chunks_exact(3 * hidden).zip(qkv.chunks_exact(3 * hidden));
            for ((new, old), &p) in rows.zip(&pos_ids) {
                assert_eq!(new[2 * hidden..], old[2 * hidden..], "V must not move");
                assert_eq!(new == old, p == 0, "position {p}: only position 0 keeps Q and K");
            }
        }
    }
}
