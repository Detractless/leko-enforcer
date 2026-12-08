//! The scalar attention loop for one (batch, head) pair, moved unchanged from `layers.rs`, so
//! `LEKO_GLIDE_OPS=scalar` gives the same bits as the code before the SIMD kernels.

use super::HeadView;

pub(super) fn attend_head(view: &HeadView, o_bh: &mut [f32], scores: &mut [f32]) {
    let head_dim = view.head_dim;
    let b_mask = view.mask;
    for i in 0..view.seq_len() {
        if b_mask[i] == 0 {
            continue; // padded query: its output stays 0.0
        }
        let (j_start, j_end) = view.key_range(i);
        let q_vec = view.q(i);
        let mut max_s = f32::NEG_INFINITY;
        for j in j_start..j_end {
            if b_mask[j] == 0 {
                scores[j] = f32::NEG_INFINITY;
                continue;
            }
            let k_vec = view.k(j);
            let mut dot = 0.0_f32;
            for d in 0..head_dim {
                dot += q_vec[d] * k_vec[d];
            }
            let s = dot * view.scale;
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

        let o_head = &mut o_bh[i * head_dim..(i + 1) * head_dim];
        for j in j_start..j_end {
            let w = scores[j] * inv_sum;
            if w == 0.0 {
                continue;
            }
            let v_vec = view.v(j);
            for d in 0..head_dim {
                o_head[d] += w * v_vec[d];
            }
        }
    }
}
