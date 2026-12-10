
// Tiled GEMM: C[m,n] (+)= A[m,k] x B[n,k]^T on simdgroup 8x8 matrices with FP32 accumulate.
// A holds the activations as f32 or half, B the FP16 weights as stored. The tile size, the grid order and the
// type the activations are staged in are function constants, so one source gives every variant.
// Layout after ggml-metal kernel_mul_mm and MLX steel GEMM: 128 threads as 2 x 2 simdgroups,
// a K step of 32, rows padded by 16 bytes in threadgroup memory, loads for the next K step
// issued before the math on the current one.

constant ushort GS_TM        [[function_constant(0)]]; // C rows (tokens) per threadgroup: 32 or 64
constant ushort GS_TN        [[function_constant(1)]]; // C columns (weight rows) per threadgroup: 32 or 64
constant bool   GS_A_HALF    [[function_constant(2)]]; // stage activations as half, else as f32
constant bool   GS_ROW_FIRST [[function_constant(3)]]; // grid x walks row tiles, so a weight tile is reused
constant bool   GS_GEGLU     [[function_constant(4)]]; // Wi GEMM: B holds 2N rows, C (half) = gelu(gate) * up
constant bool   GS_A_SRC_HALF [[function_constant(5)]]; // the A buffer holds half, else f32

#define GS_BK 32
#define GS_SB (GS_BK + 8)

template <typename TS>
inline vec<TS, 4> gs_load_a(device const TS* A, uint r, uint k, uint M, uint K, bool edge, bool vec) {
    if (!edge) {
        return *(device const ::vec<TS, 4>*)(A + r * K + k);
    }
    if (vec) {
        return (r < M && k < K) ? *(device const ::vec<TS, 4>*)(A + r * K + k) : ::vec<TS, 4>(TS(0));
    }
    ::vec<TS, 4> v = ::vec<TS, 4>(TS(0));
    for (uint e = 0; e < 4; ++e) {
        if (r < M && k + e < K) {
            v[e] = A[r * K + k + e];
        }
    }
    return v;
}

inline half4 gs_load_b(device const half* B, uint r, uint k, uint N, uint K, bool edge, bool vec) {
    if (!edge) {
        return *(device const half4*)(B + r * K + k);
    }
    if (vec) {
        return (r < N && k < K) ? *(device const half4*)(B + r * K + k) : half4(0.0h);
    }
    half4 v = half4(0.0h);
    for (uint e = 0; e < 4; ++e) {
        if (r < N && k + e < K) {
            v[e] = B[r * K + k + e];
        }
    }
    return v;
}

// B row behind staged row t of a column tile. With GeGLU a tile covers TN / 2 outputs: the
// first half of the staged rows are their gate rows, the second half their up rows (N further).
inline uint gs_b_row(uint col0, ushort t, ushort TN, uint N) {
    return col0 + t + ((GS_GEGLU && t >= TN / 2) ? N - TN / 2 : 0);
}

// One K step of A and B held in registers, A in the type of its buffer: TM*32 activations and
// TN*32 halves over 128 threads.
template <ushort TM, ushort TN, typename TS>
struct GsRegs {
    vec<TS, 4> a[TM / 16];
    half4 b[TN / 16];
};

// Bounds checks only on edge tiles: a partial row or column tile, the last partial K step, or
// a K that is not a multiple of 4 (rows not 16-byte aligned).
template <ushort TM, ushort TN, typename TS>
inline void gs_fetch(thread GsRegs<TM, TN, TS>& g, device const TS* A, device const half* B,
                     uint row0, uint col0, uint k0, uint M, uint N, uint K, bool vec, ushort tid) {
    const bool edge_k = !vec || k0 + GS_BK > K;
    const bool edge_a = edge_k || row0 + TM > M;
    const bool edge_b = edge_k || col0 + (GS_GEGLU ? TN / 2 : TN) > N;
    for (ushort i = 0; i < TM / 16; ++i) {
        ushort idx = tid + i * 128;
        g.a[i] = gs_load_a(A, row0 + idx / 8, k0 + (idx % 8) * 4, M, K, edge_a, vec);
    }
    for (ushort i = 0; i < TN / 16; ++i) {
        ushort idx = tid + i * 128;
        g.b[i] = gs_load_b(B, gs_b_row(col0, idx / 8, TN, N), k0 + (idx % 8) * 4, GS_GEGLU ? 2 * N : N, K, edge_b, vec);
    }
}

template <ushort TM, ushort TN, typename TA, typename TS>
inline void gs_body(device const TS* A, device const half* B, device float* C,
                    uint M, uint N, uint K, bool add_c, threadgroup char* shmem,
                    uint2 tg_pos, ushort tid, ushort sg, ushort lane) {
    constexpr ushort SA = GS_BK + 16 / sizeof(TA);
    constexpr ushort MR = TM / 16;
    constexpr ushort NR = TN / 16;
    // GeGLU: accumulators j < NP hold the gate sums, j + NP the up sums of the same outputs,
    // so a simdgroup owns NP output blocks and a tile TN / 2 output columns.
    constexpr ushort NP = NR / 2;
    const bool add = add_c && !GS_GEGLU;
    const ushort tcols = GS_GEGLU ? TN / 2 : TN;
    threadgroup TA* As = (threadgroup TA*)shmem;
    threadgroup half* Bs = (threadgroup half*)(shmem + TM * SA * sizeof(TA));
    threadgroup float* Cw = (threadgroup float*)(shmem + TM * SA * sizeof(TA) + TN * GS_SB * 2) + sg * 64;

    const uint row0 = (GS_ROW_FIRST ? tg_pos.x : tg_pos.y) * TM;
    const uint col0 = (GS_ROW_FIRST ? tg_pos.y : tg_pos.x) * tcols;
    const ushort srl = (sg / 2) * (TM / 2);
    const ushort scl = (sg % 2) * (tcols / 2);

    // With the residual add every block starts from C, so a row sums in the same order whether
    // it lands in a full block or an edge block. In an edge block each lane reads its own two
    // elements of C straight into the accumulator (zeros outside C): no scratch, no barrier.
    // Lane (fm, fn) layout of a simdgroup 8x8 matrix as in MLX steel.
    const ushort fq = lane / 4;
    const ushort fm = (fq & 4) + ((lane / 2) % 4);
    const ushort fn = (fq & 2) * 2 + (lane % 2) * 2;
    simdgroup_float8x8 acc[MR][NR];
    #pragma clang loop unroll(full)
    for (ushort i = 0; i < MR; ++i) {
        #pragma clang loop unroll(full)
        for (ushort j = 0; j < NR; ++j) {
            uint r = row0 + srl + i * 8, c = col0 + scl + j * 8;
            if (add && r + 8 <= M && c + 8 <= N) {
                simdgroup_load(acc[i][j], C + r * N + c, N);
            } else {
                acc[i][j] = make_filled_simdgroup_matrix<float, 8>(0.0f);
                if (add && r < M && c < N) {
                    uint gr = r + fm, gc = c + fn;
                    float2 v = float2(0.0f);
                    if (gr < M && gc < N) {
                        v.x = C[gr * N + gc];
                    }
                    if (gr < M && gc + 1 < N) {
                        v.y = C[gr * N + gc + 1];
                    }
                    reinterpret_cast<thread float2&>(acc[i][j].thread_elements()) = v;
                }
            }
        }
    }

    const bool vec = (K & 3) == 0;
    GsRegs<TM, TN, TS> g;
    gs_fetch<TM, TN, TS>(g, A, B, row0, col0, 0, M, N, K, vec, tid);
    for (uint k0 = 0; k0 < K; k0 += GS_BK) {
        threadgroup_barrier(mem_flags::mem_threadgroup);
        for (ushort i = 0; i < MR; ++i) {
            ushort idx = tid + i * 128;
            *(threadgroup ::vec<TA, 4>*)(As + (idx / 8) * SA + (idx % 8) * 4) = ::vec<TA, 4>(g.a[i]);
        }
        for (ushort i = 0; i < NR; ++i) {
            ushort idx = tid + i * 128;
            *(threadgroup half4*)(Bs + (idx / 8) * GS_SB + (idx % 8) * 4) = g.b[i];
        }
        threadgroup_barrier(mem_flags::mem_threadgroup);
        if (k0 + GS_BK < K) {
            gs_fetch<TM, TN, TS>(g, A, B, row0, col0, k0 + GS_BK, M, N, K, vec, tid);
        }
        for (ushort kk = 0; kk < GS_BK; kk += 8) {
            simdgroup_matrix<TA, 8, 8> a[MR];
            simdgroup_half8x8 b[NR];
            for (ushort i = 0; i < MR; ++i) {
                simdgroup_load(a[i], As + (srl + i * 8) * SA + kk, SA);
            }
            for (ushort j = 0; j < NR; ++j) {
                const ushort t = GS_GEGLU ? scl + (j % NP) * 8 + (j / NP) * (TN / 2) : scl + j * 8;
                simdgroup_load(b[j], Bs + t * GS_SB + kk, GS_SB, ulong2(0, 0), true);
            }
            for (ushort i = 0; i < MR; ++i) {
                for (ushort j = 0; j < NR; ++j) {
                    simdgroup_multiply_accumulate(acc[i][j], a[i], b[j], acc[i][j]);
                }
            }
        }
    }

    // GeGLU (gelu(gate) * up, erf as on the CPU path): each lane works on its own two elements
    // and stores them as half, the type the next GEMM stages them in anyway.
    if (GS_GEGLU) {
        device half* Ch = (device half*)C;
        for (ushort i = 0; i < MR; ++i) {
            for (ushort j = 0; j < NP; ++j) {
                const float2 gate = reinterpret_cast<thread float2&>(acc[i][j].thread_elements());
                const float2 up = reinterpret_cast<thread float2&>(acc[i][j + NP].thread_elements());
                const uint gr = row0 + srl + i * 8 + fm, gc = col0 + scl + j * 8 + fn;
                if (gr < M && gc < N) {
                    Ch[gr * N + gc] = half(0.5f * gate.x * (1.0f + erf_approx(gate.x * INV_SQRT_2)) * up.x);
                }
                if (gr < M && gc + 1 < N) {
                    Ch[gr * N + gc + 1] = half(0.5f * gate.y * (1.0f + erf_approx(gate.y * INV_SQRT_2)) * up.y);
                }
            }
        }
        return;
    }

    // Full blocks store straight to C; edge blocks go through this simdgroup's 8x8 scratch.
    // The accumulator already holds C when adding, so edge blocks write it back as is.
    for (ushort i = 0; i < MR; ++i) {
        for (ushort j = 0; j < NR; ++j) {
            uint r = row0 + srl + i * 8, c = col0 + scl + j * 8;
            if (r + 8 <= M && c + 8 <= N) {
                simdgroup_store(acc[i][j], C + r * N + c, N);
                continue;
            }
            if (r >= M || c >= N) {
                continue;
            }
            simdgroup_store(acc[i][j], Cw, 8);
            simdgroup_barrier(mem_flags::mem_threadgroup);
            for (ushort e = lane; e < 64; e += 32) {
                uint gr = r + e / 8, gc = c + e % 8;
                if (gr < M && gc < N) {
                    C[gr * N + gc] = Cw[e];
                }
            }
            simdgroup_barrier(mem_flags::mem_threadgroup);
        }
    }
}

template <typename TA, typename TS>
inline void gs_tiles(device const TS* A, device const half* B, device float* C,
                     uint M, uint N, uint K, bool add, threadgroup char* shmem,
                     uint2 tg_pos, ushort tid, ushort sg, ushort lane) {
    if (GS_TM == 64 && GS_TN == 64) {
        gs_body<64, 64, TA, TS>(A, B, C, M, N, K, add, shmem, tg_pos, tid, sg, lane);
    } else if (GS_TM == 64) {
        gs_body<64, 32, TA, TS>(A, B, C, M, N, K, add, shmem, tg_pos, tid, sg, lane);
    } else if (GS_TN == 64) {
        gs_body<32, 64, TA, TS>(A, B, C, M, N, K, add, shmem, tg_pos, tid, sg, lane);
    } else {
        gs_body<32, 32, TA, TS>(A, B, C, M, N, K, add, shmem, tg_pos, tid, sg, lane);
    }
}

kernel void gemm_nt_f32_f16_simd(
    device const float* A            [[buffer(0)]],
    device const half*  B            [[buffer(1)]],
    device float*       C            [[buffer(2)]],
    constant uint&      M            [[buffer(3)]],
    constant uint&      N            [[buffer(4)]],
    constant uint&      K            [[buffer(5)]],
    constant uint&      add_residual [[buffer(6)]],
    threadgroup char*   shmem        [[threadgroup(0)]],
    uint2               tg_pos       [[threadgroup_position_in_grid]],
    ushort              tid          [[thread_index_in_threadgroup]],
    ushort              sg           [[simdgroup_index_in_threadgroup]],
    ushort              lane         [[thread_index_in_simdgroup]]
) {
    const bool add = add_residual != 0;
    device const half* Ah = (device const half*)A;
    if (GS_A_HALF && GS_A_SRC_HALF) {
        gs_tiles<half, half>(Ah, B, C, M, N, K, add, shmem, tg_pos, tid, sg, lane);
    } else if (GS_A_HALF) {
        gs_tiles<half, float>(A, B, C, M, N, K, add, shmem, tg_pos, tid, sg, lane);
    } else if (GS_A_SRC_HALF) {
        gs_tiles<float, half>(Ah, B, C, M, N, K, add, shmem, tg_pos, tid, sg, lane);
    } else {
        gs_tiles<float, float>(A, B, C, M, N, K, add, shmem, tg_pos, tid, sg, lane);
    }
}
