// Tiled GEMM straight from the q8 weight file: C[m,n] (+)= A[m,k] x W[n,k]^T. W is stored as int8
// codes in panels of 16 channels with one f32 scale per channel and 64-K block (layout notes in
// msi/gemm_q8/layout.rs). Each thread reads 4 codes of one channel, turns them into float, applies
// the block scale and stages the result as half. Everything after that fetch is the FP16 kernel:
// 128 threads as 2 x 2 simdgroups, a 64 x 32 tile, a K step of 32, FP32 accumulate, loads for the
// next K step issued before the math on the current one. Activations are not quantized.
// The file has no N or K tails (n % 16 == 0, k % 64 == 0) and the host only picks this kernel when
// n % 32 == 0 as well, so the last row tile is the only edge. GS_A_SRC_HALF and GS_GEGLU of
// gemm_simd.metal mean the same here: A holds half, and the Wi GEMM stores gelu(gate) * up as half.

#define GQ_TM 64
#define GQ_TN 32
#define GQ_BK 32
#define GQ_S (GQ_BK + 8)

// One K step of A and W held in registers, A in the type of its buffer: 64 x 32 activations and
// 32 x 32 halves over 128 threads.
template <typename TS>
struct GqRegs {
    vec<TS, 4> a[GQ_TM / 16];
    half4 b[GQ_TN / 16];
};

// `W` points at the codes of this matrix, `S` at its scales, `nb` is K / 64.
template <typename TS>
inline void gq_fetch(thread GqRegs<TS>& g, device const TS* A, device const char* W, device const float* S,
                     uint row0, uint col0, uint k0, uint M, uint N, uint K, uint nb, ushort tid) {
    const bool edge = row0 + GQ_TM > M;
    for (ushort i = 0; i < GQ_TM / 16; ++i) {
        ushort idx = tid + i * 128;
        uint r = row0 + idx / 8;
        g.a[i] = vec<TS, 4>(TS(0));
        if (!edge || r < M) {
            g.a[i] = *(device const vec<TS, 4>*)(A + r * K + k0 + (idx % 8) * 4);
        }
    }
    for (ushort i = 0; i < GQ_TN / 16; ++i) {
        ushort idx = tid + i * 128;
        uint c = gs_b_row(col0, idx / 8, GQ_TN, N);
        uint panel = c / 16, ch = c % 16;
        // Byte (kk / 4) * 64 + ch * 4 + kk % 4 of the panel: 4 K values of one channel in a row.
        char4 codes = *(device const char4*)(W + panel * 16 * K + (k0 / 4 + idx % 8) * 64 + ch * 4);
        float scale = S[(panel * nb + k0 / 64) * 16 + ch];
        g.b[i] = half4(float4(codes) * scale);
    }
}

template <typename TS>
inline void gq_body(device const TS* A, device const char* W, device float* C, device const float* S,
                    uint M, uint N, uint K, bool add_c, threadgroup char* shmem,
                    uint2 tg_pos, ushort tid, ushort sg, ushort lane) {
    constexpr ushort MR = GQ_TM / 16;
    constexpr ushort NR = GQ_TN / 16;
    // GeGLU: accumulator 0 holds the gate sums, accumulator NP the up sums of the same outputs,
    // so a tile covers GQ_TN / 2 output columns (one panel of gate rows and one of up rows).
    constexpr ushort NP = NR / 2;
    const ushort tcols = GS_GEGLU ? GQ_TN / 2 : GQ_TN;
    threadgroup half* As = (threadgroup half*)shmem;
    threadgroup half* Bs = As + GQ_TM * GQ_S;
    threadgroup float* Cw = (threadgroup float*)(shmem + (GQ_TM + GQ_TN) * GQ_S * 2) + sg * 64;

    // Grid x walks the row tiles, so neighbors in x reuse one weight tile from cache.
    const uint row0 = tg_pos.x * GQ_TM;
    const uint col0 = tg_pos.y * tcols;
    const ushort srl = (sg / 2) * (GQ_TM / 2);
    const ushort scl = (sg % 2) * (tcols / 2);
    const bool add = add_c && !GS_GEGLU;
    const uint nb = K / 64;

    // With the residual add every block starts from C. In the last row tile each lane reads its
    // own two elements of C straight into the accumulator (zeros below the last row).
    const ushort fq = lane / 4;
    const ushort fm = (fq & 4) + ((lane / 2) % 4);
    const ushort fn = (fq & 2) * 2 + (lane % 2) * 2;
    simdgroup_float8x8 acc[MR][NR];
    #pragma clang loop unroll(full)
    for (ushort i = 0; i < MR; ++i) {
        #pragma clang loop unroll(full)
        for (ushort j = 0; j < NR; ++j) {
            uint r = row0 + srl + i * 8, c = col0 + scl + j * 8;
            if (add && r + 8 <= M) {
                simdgroup_load(acc[i][j], C + r * N + c, N);
            } else {
                acc[i][j] = make_filled_simdgroup_matrix<float, 8>(0.0f);
                if (add && r + fm < M) {
                    device const float* src = C + (r + fm) * N + c + fn;
                    reinterpret_cast<thread float2&>(acc[i][j].thread_elements()) = float2(src[0], src[1]);
                }
            }
        }
    }

    GqRegs<TS> g;
    gq_fetch<TS>(g, A, W, S, row0, col0, 0, M, N, K, nb, tid);
    for (uint k0 = 0; k0 < K; k0 += GQ_BK) {
        threadgroup_barrier(mem_flags::mem_threadgroup);
        for (ushort i = 0; i < MR; ++i) {
            ushort idx = tid + i * 128;
            *(threadgroup half4*)(As + (idx / 8) * GQ_S + (idx % 8) * 4) = half4(g.a[i]);
        }
        for (ushort i = 0; i < NR; ++i) {
            ushort idx = tid + i * 128;
            *(threadgroup half4*)(Bs + (idx / 8) * GQ_S + (idx % 8) * 4) = g.b[i];
        }
        threadgroup_barrier(mem_flags::mem_threadgroup);
        if (k0 + GQ_BK < K) {
            gq_fetch<TS>(g, A, W, S, row0, col0, k0 + GQ_BK, M, N, K, nb, tid);
        }
        for (ushort kk = 0; kk < GQ_BK; kk += 8) {
            simdgroup_half8x8 a[MR];
            simdgroup_half8x8 b[NR];
            for (ushort i = 0; i < MR; ++i) {
                simdgroup_load(a[i], As + (srl + i * 8) * GQ_S + kk, GQ_S);
            }
            for (ushort j = 0; j < NR; ++j) {
                const ushort t = GS_GEGLU ? scl + (j % NP) * 8 + (j / NP) * (GQ_TN / 2) : scl + j * 8;
                simdgroup_load(b[j], Bs + t * GQ_S + kk, GQ_S, ulong2(0, 0), true);
            }
            for (ushort i = 0; i < MR; ++i) {
                for (ushort j = 0; j < NR; ++j) {
                    simdgroup_multiply_accumulate(acc[i][j], a[i], b[j], acc[i][j]);
                }
            }
        }
    }

    // GeGLU as in gemm_simd.metal: each lane stores its own two elements as half.
    if (GS_GEGLU) {
        device half* Ch = (device half*)C;
        for (ushort i = 0; i < MR; ++i) {
            for (ushort j = 0; j < NP; ++j) {
                const float2 gate = reinterpret_cast<thread float2&>(acc[i][j].thread_elements());
                const float2 up = reinterpret_cast<thread float2&>(acc[i][j + NP].thread_elements());
                const uint gr = row0 + srl + i * 8 + fm, gc = col0 + scl + j * 8 + fn;
                if (gr < M) {
                    const float2 y = 0.5f * gate * (1.0f + float2(erf_approx(gate.x * INV_SQRT_2), erf_approx(gate.y * INV_SQRT_2))) * up;
                    *(device half2*)(Ch + gr * N + gc) = half2(y);
                }
            }
        }
        return;
    }

    // Full blocks store straight to C; blocks of the last row tile go through this simdgroup's
    // 8x8 scratch. The accumulator already holds C when adding, so they write it back as is.
    for (ushort i = 0; i < MR; ++i) {
        for (ushort j = 0; j < NR; ++j) {
            uint r = row0 + srl + i * 8, c = col0 + scl + j * 8;
            if (r + 8 <= M) {
                simdgroup_store(acc[i][j], C + r * N + c, N);
                continue;
            }
            if (r >= M) {
                continue;
            }
            simdgroup_store(acc[i][j], Cw, 8);
            simdgroup_barrier(mem_flags::mem_threadgroup);
            for (ushort e = lane; e < 64; e += 32) {
                uint gr = r + e / 8;
                if (gr < M) {
                    C[gr * N + c + e % 8] = Cw[e];
                }
            }
            simdgroup_barrier(mem_flags::mem_threadgroup);
        }
    }
}

kernel void gemm_q8_nt_simd(
    device const float* A            [[buffer(0)]],
    device const char*  W            [[buffer(1)]],
    device float*       C            [[buffer(2)]],
    constant uint&      M            [[buffer(3)]],
    constant uint&      N            [[buffer(4)]],
    constant uint&      K            [[buffer(5)]],
    constant uint&      add_residual [[buffer(6)]],
    device const float* S            [[buffer(7)]],
    threadgroup char*   shmem        [[threadgroup(0)]],
    uint2               tg_pos       [[threadgroup_position_in_grid]],
    ushort              tid          [[thread_index_in_threadgroup]],
    ushort              sg           [[simdgroup_index_in_threadgroup]],
    ushort              lane         [[thread_index_in_simdgroup]]
) {
    const bool add = add_residual != 0;
    if (GS_A_SRC_HALF) {
        gq_body<half>((device const half*)A, W, C, S, M, N, K, add, shmem, tg_pos, tid, sg, lane);
    } else {
        gq_body<float>(A, W, C, S, M, N, K, add, shmem, tg_pos, tid, sg, lane);
    }
}
