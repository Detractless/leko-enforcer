// Tiled attention on simdgroup 8x8 matrices (FlashAttention layout), FP32 math. The output is
// stored as half: the Wo GEMM that reads it stages its input as half anyway, so the result is
// the same to the bit and the store and the read move half the bytes.
// One simdgroup (32 threads) owns AT_QB blocks of 8 queries of one head and walks the keys in
// blocks of 8: S = Q K^T as 8 products over the 64 head dims, an online softmax per query row
// on the lane-held elements, then O += P V as 8 more products. Q and O stay in registers; K and
// V are read straight from the qkv buffer, with row indices clamped so no lane reads past the
// sequence. Local layers visit only key blocks that touch |i - j| <= window_half and mask the
// corners per element, so the window is exact. No threadgroup memory, no barriers.
// Query tiles and key blocks are laid out from the first real token of a row (the left padding
// length, read from the position ids), so a row sums in the same order whatever padding its
// batch gives it, and a padded batch matches one by one runs to the bit.

#define AT_HD 64 // head dim this kernel is built for (8 chunks of 8)
#define AT_QB 1  // query blocks of 8 per simdgroup (1 measured faster than 2 and 4); forward.rs uses 8 * AT_QB
#define AT_MASKED -1.0e30f

// The two elements of an 8x8 simdgroup matrix this lane holds: row fm, columns fn and fn + 1.
#define AT_EL(m) reinterpret_cast<thread float2&>((m).thread_elements())

// Reduce over the four lanes that hold one matrix row (they differ in lane bits 0 and 3).
inline float at_row_max(float v) {
    v = max(v, simd_shuffle_xor(v, (ushort)1));
    return max(v, simd_shuffle_xor(v, (ushort)8));
}

inline float at_row_sum(float v) {
    v += simd_shuffle_xor(v, (ushort)1);
    return v + simd_shuffle_xor(v, (ushort)8);
}

kernel void attn_tiled(
    device const float*   qkv         [[buffer(0)]],
    device const int64_t* mask        [[buffer(1)]],
    device half*          out         [[buffer(2)]],
    constant uint&        seq_len     [[buffer(3)]],
    constant uint&        num_heads   [[buffer(4)]],
    constant int&         window_half [[buffer(5)]],
    device const int64_t* pos_ids     [[buffer(6)]],
    uint3                 tg_pos      [[threadgroup_position_in_grid]],
    ushort                lane        [[thread_index_in_simdgroup]]
) {
    const uint hidden = num_heads * AT_HD;
    const uint stride = 3 * hidden;
    const uint head = tg_pos.y * AT_HD;
    const uint tok0 = tg_pos.z * seq_len;
    const int len = int(seq_len);
    const int last = len - 1;
    // Left padding of this row: positions count real tokens, and the last token is real.
    const int pad = clamp(last - int(pos_ids[tok0 + uint(last)]), 0, last);
    // First query of this tile and first key block: both line up with `pad`, so they may start
    // before token 0. The grid has one spare tile for that shift.
    const int i0 = int(tg_pos.x) * (8 * AT_QB) - (8 * AT_QB - pad % (8 * AT_QB)) % (8 * AT_QB);
    const int k0 = -((8 - pad % 8) % 8);
    if (i0 >= len) {
        return;
    }
    // Lane (fm, fn) layout of a simdgroup 8x8 matrix as in MLX steel.
    const ushort fq = lane / 4;
    const ushort fm = (fq & 4) + ((lane / 2) % 4);
    const ushort fn = (fq & 2) * 2 + (lane % 2) * 2;
    const float scale = rsqrt(float(AT_HD));

    simdgroup_float8x8 q[AT_QB][8];
    simdgroup_float8x8 o[AT_QB][8];
    float m[AT_QB];
    float l[AT_QB];
    #pragma clang loop unroll(full)
    for (ushort b = 0; b < AT_QB; ++b) {
        const uint qi = uint(clamp(i0 + b * 8 + fm, 0, last));
        device const float2* pq = (device const float2*)(qkv + (tok0 + qi) * stride + head + fn);
        #pragma clang loop unroll(full)
        for (ushort c = 0; c < 8; ++c) {
            AT_EL(q[b][c]) = pq[c * 4] * scale;
            o[b][c] = make_filled_simdgroup_matrix<float, 8>(0.0f);
        }
        m[b] = AT_MASKED;
        l[b] = 0.0f;
    }

    const bool local = window_half >= 0;
    const int wh = window_half;
    int j_lo = k0;
    int j_hi = len;
    if (local) {
        j_lo = k0 + (max(i0 - wh - k0, 0) / 8) * 8;
        j_hi = min(len, i0 + 8 * AT_QB + wh);
    }

    for (int j0 = j_lo; j0 < j_hi; j0 += 8) {
        // K^T block: this lane holds head dim fm of keys fn and fn + 1.
        const int2 kj = int2(j0 + fn, j0 + fn + 1);
        const uint2 kc = uint2(clamp(kj, int2(0), int2(last)));
        device const float* pka = qkv + (tok0 + kc.x) * stride + hidden + head + fm;
        device const float* pkb = qkv + (tok0 + kc.y) * stride + hidden + head + fm;
        simdgroup_float8x8 s[AT_QB];
        #pragma clang loop unroll(full)
        for (ushort b = 0; b < AT_QB; ++b) {
            s[b] = make_filled_simdgroup_matrix<float, 8>(0.0f);
        }
        #pragma clang loop unroll(full)
        for (ushort c = 0; c < 8; ++c) {
            simdgroup_float8x8 kt;
            AT_EL(kt) = float2(pka[c * 8], pkb[c * 8]);
            #pragma clang loop unroll(full)
            for (ushort b = 0; b < AT_QB; ++b) {
                simdgroup_multiply_accumulate(s[b], q[b][c], kt, s[b]);
            }
        }

        // Online softmax per query row. Masked keys never win the max and get weight zero.
        const bool2 key_ok = (uint2(kj) < uint2(seq_len)) && bool2(mask[tok0 + kc.x] != 0, mask[tok0 + kc.y] != 0);
        #pragma clang loop unroll(full)
        for (ushort b = 0; b < AT_QB; ++b) {
            bool2 ok = key_ok;
            if (local) {
                const int2 dist = abs(kj - (i0 + b * 8 + fm));
                ok = ok && (dist <= int2(wh));
            }
            const float2 sv = select(float2(AT_MASKED), AT_EL(s[b]), ok);
            const float m_new = max(m[b], at_row_max(max(sv.x, sv.y)));
            const float alpha = exp(m[b] - m_new);
            const float2 p = select(float2(0.0f), exp(sv - m_new), ok);
            m[b] = m_new;
            l[b] = l[b] * alpha + p.x + p.y;
            AT_EL(s[b]) = p;
            #pragma clang loop unroll(full)
            for (ushort c = 0; c < 8; ++c) {
                AT_EL(o[b][c]) *= alpha;
            }
        }

        // V block: this lane holds key fm, head dims fn and fn + 1 of each chunk.
        const uint vj = uint(clamp(j0 + fm, 0, last));
        device const float2* pv = (device const float2*)(qkv + (tok0 + vj) * stride + 2 * hidden + head + fn);
        #pragma clang loop unroll(full)
        for (ushort c = 0; c < 8; ++c) {
            simdgroup_float8x8 v;
            AT_EL(v) = pv[c * 4];
            #pragma clang loop unroll(full)
            for (ushort b = 0; b < AT_QB; ++b) {
                simdgroup_multiply_accumulate(o[b][c], s[b], v, o[b][c]);
            }
        }
    }

    #pragma clang loop unroll(full)
    for (ushort b = 0; b < AT_QB; ++b) {
        const uint qi = uint(i0 + b * 8 + fm);
        const float sum = at_row_sum(l[b]);
        if (qi < seq_len) {
            const float inv = (mask[tok0 + qi] != 0 && sum > 0.0f) ? (1.0f / sum) : 0.0f;
            device half2* po = (device half2*)(out + (tok0 + qi) * hidden + head + fn);
            #pragma clang loop unroll(full)
            for (ushort c = 0; c < 8; ++c) {
                po[c * 4] = half2(AT_EL(o[b][c]) * inv);
            }
        }
    }
}
