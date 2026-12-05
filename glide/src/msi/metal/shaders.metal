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

kernel void embed_and_norm(
    device const int64_t* ids       [[buffer(0)]],
    device const half*    tok_emb   [[buffer(1)]],
    device const half*    emb_norm  [[buffer(2)]],
    device float*         out       [[buffer(3)]],
    constant uint&        hidden    [[buffer(4)]],
    constant float&       eps       [[buffer(5)]],
    uint                  tg_id     [[threadgroup_position_in_grid]],
    uint                  tid       [[thread_index_in_threadgroup]],
    uint                  simd_lane [[thread_index_in_simdgroup]],
    uint                  simd_id   [[simdgroup_index_in_threadgroup]]
) {
    threadgroup float s_buf[8];
    int64_t tok = ids[tg_id];
    uint base_emb = uint(tok) * hidden;
    uint base_out = tg_id * hidden;

    float v[4];
    float local_sum = 0.0f;
    for (uint i = 0; i < 4; ++i) {
        uint d = tid + i * 256;
        v[i] = float(tok_emb[base_emb + d]);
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

kernel void layer_norm_no_bias(
    device const float* x       [[buffer(0)]],
    device const half*  weight  [[buffer(1)]],
    device float*       out     [[buffer(2)]],
    constant uint&      hidden  [[buffer(3)]],
    constant float&     eps     [[buffer(4)]],
    uint                tg_id   [[threadgroup_position_in_grid]],
    uint                tid     [[thread_index_in_threadgroup]],
    uint                simd_lane [[thread_index_in_simdgroup]],
    uint                simd_id [[simdgroup_index_in_threadgroup]]
) {
    threadgroup float s_buf[8];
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
        out[base + d] = (v[i] - mean) * inv_std * float(weight[d]);
    }
}

kernel void gemm_nt_f32_f16(
    device const float* A            [[buffer(0)]],
    device const half*  B            [[buffer(1)]],
    device float*       C            [[buffer(2)]],
    constant uint&      M            [[buffer(3)]],
    constant uint&      N            [[buffer(4)]],
    constant uint&      K            [[buffer(5)]],
    constant uint&      add_residual [[buffer(6)]],
    uint2               tg_pos       [[threadgroup_position_in_grid]],
    uint                tid          [[thread_index_in_threadgroup]],
    uint                sgid         [[simdgroup_index_in_threadgroup]]
) {
    threadgroup float As[32][32];
    threadgroup float Bs[32][32];
    threadgroup float Cs[32][32];

    uint row_base = tg_pos.y * 32;
    uint col_base = tg_pos.x * 32;
    uint sg_r = sgid / 2;
    uint sg_c = sgid % 2;

    simdgroup_float8x8 acc[2][2];
    for (uint i = 0; i < 2; ++i) {
        for (uint j = 0; j < 2; ++j) {
            acc[i][j] = make_filled_simdgroup_matrix<float, 8, 8>(0.0f);
        }
    }

    for (uint k0 = 0; k0 < K; k0 += 32) {
        for (uint idx = tid; idx < 1024; idx += 128) {
            uint r = idx / 32;
            uint c = idx % 32;
            uint gr = row_base + r;
            uint gc = col_base + r;
            uint gk = k0 + c;
            As[r][c] = (gr < M && gk < K) ? A[gr * K + gk] : 0.0f;
            Bs[r][c] = (gc < N && gk < K) ? float(B[gc * K + gk]) : 0.0f;
        }
        threadgroup_barrier(mem_flags::mem_threadgroup);

        for (uint kk = 0; kk < 32; kk += 8) {
            simdgroup_float8x8 a_frag[2];
            simdgroup_float8x8 b_frag[2];
            for (uint i = 0; i < 2; ++i) {
                simdgroup_load(a_frag[i], &As[sg_r * 16 + i * 8][kk], 32, ulong2(0, 0), false);
            }
            for (uint j = 0; j < 2; ++j) {
                simdgroup_load(b_frag[j], &Bs[sg_c * 16 + j * 8][kk], 32, ulong2(0, 0), true);
            }
            for (uint i = 0; i < 2; ++i) {
                for (uint j = 0; j < 2; ++j) {
                    simdgroup_multiply_accumulate(acc[i][j], a_frag[i], b_frag[j], acc[i][j]);
                }
            }
        }
        threadgroup_barrier(mem_flags::mem_threadgroup);
    }

    for (uint i = 0; i < 2; ++i) {
        for (uint j = 0; j < 2; ++j) {
            simdgroup_store(acc[i][j], &Cs[sg_r * 16 + i * 8][sg_c * 16 + j * 8], 32, ulong2(0, 0), false);
        }
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);

    for (uint idx = tid; idx < 1024; idx += 128) {
        uint r = idx / 32;
        uint c = idx % 32;
        uint gr = row_base + r;
        uint gc = col_base + c;
        if (gr < M && gc < N) {
            float val = Cs[r][c];
            if (add_residual != 0) {
                C[gr * N + gc] += val;
            } else {
                C[gr * N + gc] = val;
            }
        }
    }
}

kernel void rope_qkv(
    device float*         qkv       [[buffer(0)]],
    device const int64_t* pos_ids   [[buffer(1)]],
    constant uint&        num_heads [[buffer(2)]],
    constant uint&        head_dim  [[buffer(3)]],
    constant float&       theta     [[buffer(4)]],
    uint                  tg_id     [[threadgroup_position_in_grid]],
    uint                  d         [[thread_index_in_threadgroup]]
) {
    uint tok = tg_id / num_heads;
    uint h = tg_id % num_heads;
    uint hidden = num_heads * head_dim;
    uint half_d = head_dim / 2;
    float pos = float(pos_ids[tok]);
    float inv_freq = 1.0f / pow(theta, float(2 * d) / float(head_dim));
    float angle = pos * inv_freq;
    float s = sin(angle);
    float c = cos(angle);

    for (uint qk = 0; qk < 2; ++qk) {
        uint base = tok * 3 * hidden + qk * hidden + h * head_dim;
        float x0 = qkv[base + d];
        float x1 = qkv[base + d + half_d];
        qkv[base + d] = x0 * c - x1 * s;
        qkv[base + d + half_d] = x1 * c + x0 * s;
    }
}

kernel void attn_bidirectional(
    device const float*   qkv         [[buffer(0)]],
    device const int64_t* mask        [[buffer(1)]],
    device float*         out         [[buffer(2)]],
    constant uint&        seq_len     [[buffer(3)]],
    constant uint&        num_heads   [[buffer(4)]],
    constant uint&        head_dim    [[buffer(5)]],
    constant int&         window_half [[buffer(6)]],
    uint                  tg_id       [[threadgroup_position_in_grid]],
    uint                  d           [[thread_index_in_threadgroup]]
) {
    uint h = tg_id % num_heads;
    uint tok = tg_id / num_heads;
    uint b = tok / seq_len;
    uint i = tok % seq_len;
    uint hidden = num_heads * head_dim;
    uint half_d = head_dim / 2;
    uint out_base = tok * hidden + h * head_dim;

    if (mask[tok] == 0) {
        out[out_base + d] = 0.0f;
        out[out_base + d + half_d] = 0.0f;
        return;
    }

    uint j_start = (window_half >= 0 && int(i) > window_half) ? uint(int(i) - window_half) : 0;
    uint j_end = (window_half >= 0) ? min(seq_len, i + uint(window_half) + 1) : seq_len;

    uint q_base = tok * 3 * hidden + h * head_dim;
    float q0 = qkv[q_base + d];
    float q1 = qkv[q_base + d + half_d];
    float scale = rsqrt(float(head_dim));

    bool first = true;
    float max_s = 0.0f;
    float sum_exp = 0.0f;
    float o0 = 0.0f;
    float o1 = 0.0f;

    for (uint j = j_start; j < j_end; ++j) {
        uint j_tok = b * seq_len + j;
        if (mask[j_tok] == 0) continue;
        uint k_base = j_tok * 3 * hidden + hidden + h * head_dim;
        float k0 = qkv[k_base + d];
        float k1 = qkv[k_base + d + half_d];
        float score = simd_sum(q0 * k0 + q1 * k1) * scale;

        float new_max = first ? score : max(max_s, score);
        float exp_old = first ? 0.0f : exp(max_s - new_max);
        float exp_cur = exp(score - new_max);
        first = false;
        sum_exp = sum_exp * exp_old + exp_cur;

        uint v_base = j_tok * 3 * hidden + 2 * hidden + h * head_dim;
        o0 = o0 * exp_old + exp_cur * qkv[v_base + d];
        o1 = o1 * exp_old + exp_cur * qkv[v_base + d + half_d];
        max_s = new_max;
    }

    float inv_sum = (sum_exp > 0.0f) ? (1.0f / sum_exp) : 0.0f;
    out[out_base + d] = o0 * inv_sum;
    out[out_base + d + half_d] = o1 * inv_sum;
}

kernel void geglu_exact(
    device const float* wi_out [[buffer(0)]],
    device float*       act    [[buffer(1)]],
    constant uint&      inter  [[buffer(2)]],
    uint                gid    [[thread_position_in_grid]]
) {
    uint tok = gid / inter;
    uint d = gid % inter;
    float gate = wi_out[tok * 2 * inter + d];
    float up = wi_out[tok * 2 * inter + inter + d];
    float gelu = 0.5f * gate * (1.0f + erf_approx(gate * INV_SQRT_2));
    act[gid] = gelu * up;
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
