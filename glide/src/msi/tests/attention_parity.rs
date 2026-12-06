//! Step 3 (M1): attention split over (batch, head) must equal the old batch-only split bit for bit.

use rayon::prelude::*;

use super::seeded;
use crate::msi::layers::attention_bidirectional;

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
                attention_bidirectional(&qkv, &mask, batch, seq_len, num_heads, head_dim, window, &mut new);
                let diff = old.iter().zip(&new).filter(|(a, b)| a.to_bits() != b.to_bits()).count();
                let max_abs = old.iter().zip(&new).map(|(a, b)| (a - b).abs()).fold(0.0_f32, f32::max);
                assert_eq!(diff, 0, "seq {seq_len} batch {batch} window {window:?}: {diff} values differ, max-abs {max_abs}");
                cases += 1;
            }
        }
    }
    println!("attention_parity: {cases} cases, max-abs 0 (bit-identical)");
}
