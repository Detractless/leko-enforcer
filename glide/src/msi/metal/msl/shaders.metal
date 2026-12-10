#include <metal_stdlib>
#include <metal_simdgroup_matrix>
using namespace metal;

constant float INV_SQRT_2 = 0.7071067811865475f;

inline float erf_approx(float x) {
    float ax = fabs(x);
    float t = 1.0f / (1.0f + 0.3275911f * ax);
    float poly = t * (0.254829592f + t * (-0.284496736f + t * (1.421413741f + t * (-1.453152027f + t * 1.061405429f))));
    float y = 1.0f - poly * exp(-ax * ax);
    return (x >= 0.0f) ? y : -y;
}

// `rows` holds the embedding row of every token, gathered by the host, so the embedding table
// itself never has to be visible to the GPU.
kernel void embed_and_norm(
    device const half*    rows      [[buffer(0)]],
    device const half*    emb_norm  [[buffer(1)]],
    device float*         out       [[buffer(2)]],
    constant uint&        hidden    [[buffer(3)]],
    constant float&       eps       [[buffer(4)]],
    uint                  tg_id     [[threadgroup_position_in_grid]],
    uint                  tid       [[thread_index_in_threadgroup]],
    uint                  simd_lane [[thread_index_in_simdgroup]],
    uint                  simd_id   [[simdgroup_index_in_threadgroup]]
) {
    threadgroup float s_buf[8];
    uint base_out = tg_id * hidden;

    float v[4];
    float local_sum = 0.0f;
    for (uint i = 0; i < 4; ++i) {
        uint d = tid + i * 256;
        v[i] = float(rows[base_out + d]);
        local_sum += v[i];
    }
    float sg_sum = simd_sum(local_sum);
    if (simd_lane == 0) s_buf[simd_id] = sg_sum;
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float total_sum = (tid < 8) ? s_buf[tid] : 0.0f;
    if (simd_id == 0) total_sum = simd_sum(total_sum);
    if (tid == 0) s_buf[0] = total_sum / float(hidden);
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float mean = s_buf[0];
    threadgroup_barrier(mem_flags::mem_threadgroup);

    float local_var = 0.0f;
    for (uint i = 0; i < 4; ++i) {
        float diff = v[i] - mean;
        local_var += diff * diff;
    }
    float sg_var = simd_sum(local_var);
    if (simd_lane == 0) s_buf[simd_id] = sg_var;
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float total_var = (tid < 8) ? s_buf[tid] : 0.0f;
    if (simd_id == 0) total_var = simd_sum(total_var);
    if (tid == 0) s_buf[0] = rsqrt(total_var / float(hidden) + eps);
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float inv_std = s_buf[0];

    for (uint i = 0; i < 4; ++i) {
        uint d = tid + i * 256;
        out[base_out + d] = (v[i] - mean) * inv_std * float(emb_norm[d]);
    }
}

// One token row per threadgroup. `W` is the stored type of the norm weight: half in the FP16
// file, float in the q8 file (its norm weights carry the folded smoothing factors). With
// out_half the result is stored as half, the type a GEMM stages its activations in.
template <typename W>
inline void layer_norm_row(device const float* x, device const W* weight, device float* out,
                           uint hidden, float eps, uint out_half, threadgroup float* s_buf,
                           uint tg_id, uint tid, uint simd_lane, uint simd_id) {
    uint base = tg_id * hidden;
    float v[4];
    float local_sum = 0.0f;
    for (uint i = 0; i < 4; ++i) {
        v[i] = x[base + tid + i * 256];
        local_sum += v[i];
    }
    float sg_sum = simd_sum(local_sum);
    if (simd_lane == 0) s_buf[simd_id] = sg_sum;
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float total_sum = (tid < 8) ? s_buf[tid] : 0.0f;
    if (simd_id == 0) total_sum = simd_sum(total_sum);
    if (tid == 0) s_buf[0] = total_sum / float(hidden);
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float mean = s_buf[0];
    threadgroup_barrier(mem_flags::mem_threadgroup);

    float local_var = 0.0f;
    for (uint i = 0; i < 4; ++i) {
        float diff = v[i] - mean;
        local_var += diff * diff;
    }
    float sg_var = simd_sum(local_var);
    if (simd_lane == 0) s_buf[simd_id] = sg_var;
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float total_var = (tid < 8) ? s_buf[tid] : 0.0f;
    if (simd_id == 0) total_var = simd_sum(total_var);
    if (tid == 0) s_buf[0] = rsqrt(total_var / float(hidden) + eps);
    threadgroup_barrier(mem_flags::mem_threadgroup);
    float inv_std = s_buf[0];

    for (uint i = 0; i < 4; ++i) {
        uint d = tid + i * 256;
        float y = (v[i] - mean) * inv_std * float(weight[d]);
        if (out_half != 0) {
            ((device half*)out)[base + d] = half(y);
        } else {
            out[base + d] = y;
        }
    }
}

kernel void layer_norm_no_bias(
    device const float* x       [[buffer(0)]],
    device const half*  weight  [[buffer(1)]],
    device float*       out     [[buffer(2)]],
    constant uint&      hidden  [[buffer(3)]],
    constant float&     eps     [[buffer(4)]],
    constant uint&      out_half [[buffer(5)]],
    uint                tg_id   [[threadgroup_position_in_grid]],
    uint                tid     [[thread_index_in_threadgroup]],
    uint                simd_lane [[thread_index_in_simdgroup]],
    uint                simd_id [[simdgroup_index_in_threadgroup]]
) {
    threadgroup float s_buf[8];
    layer_norm_row(x, weight, out, hidden, eps, out_half, s_buf, tg_id, tid, simd_lane, simd_id);
}

kernel void layer_norm_no_bias_f32(
    device const float* x       [[buffer(0)]],
    device const float* weight  [[buffer(1)]],
    device float*       out     [[buffer(2)]],
    constant uint&      hidden  [[buffer(3)]],
    constant float&     eps     [[buffer(4)]],
    constant uint&      out_half [[buffer(5)]],
    uint                tg_id   [[threadgroup_position_in_grid]],
    uint                tid     [[thread_index_in_threadgroup]],
    uint                simd_lane [[thread_index_in_simdgroup]],
    uint                simd_id [[simdgroup_index_in_threadgroup]]
) {
    threadgroup float s_buf[8];
    layer_norm_row(x, weight, out, hidden, eps, out_half, s_buf, tg_id, tid, simd_lane, simd_id);
}

// RoPE on Q and K in place. One thread owns one rotation pair (dims d and d + head_dim / 2) of
// one token: the angle is the same for every head, so its sin and cos are computed once and
// reused for the 2 * num_heads blocks of Q and K, which sit back to back in the qkv row.
kernel void rope_qkv(
    device float*         qkv       [[buffer(0)]],
    device const int64_t* pos_ids   [[buffer(1)]],
    constant uint&        num_heads [[buffer(2)]],
    constant uint&        head_dim  [[buffer(3)]],
    constant float&       theta     [[buffer(4)]],
    uint                  tok       [[threadgroup_position_in_grid]],
    uint                  d         [[thread_index_in_threadgroup]]
) {
    uint hidden = num_heads * head_dim;
    uint half_d = head_dim / 2;
    float pos = float(pos_ids[tok]);
    float inv_freq = 1.0f / pow(theta, float(2 * d) / float(head_dim));
    float angle = pos * inv_freq;
    float s = sin(angle);
    float c = cos(angle);

    device float* row = qkv + tok * 3 * hidden + d;
    for (uint blk = 0; blk < 2 * num_heads; ++blk) {
        float x0 = row[blk * head_dim];
        float x1 = row[blk * head_dim + half_d];
        row[blk * head_dim] = x0 * c - x1 * s;
        row[blk * head_dim + half_d] = x1 * c + x0 * s;
    }
}

kernel void pool_last2(
    device const float* hidden_buf [[buffer(0)]],
    device float*       pooled     [[buffer(1)]],
    constant uint&      seq_len    [[buffer(2)]],
    constant uint&      hidden     [[buffer(3)]],
    uint                gid        [[thread_position_in_grid]]
) {
    uint b = gid / hidden;
    uint d = gid % hidden;
    uint src_tok = b * seq_len + (seq_len - 2);
    pooled[gid] = hidden_buf[src_tok * hidden + d];
}
