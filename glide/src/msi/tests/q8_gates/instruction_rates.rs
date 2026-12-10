//! Single-thread throughput of the instructions the plain AVX2 tile is built from (x86_64 only),
//! printed by the speed probe as `Q8_PROBE` lines with shape `instr`, plus the inner step of the
//! 512-bit VNNI tile in three forms.

use std::time::Instant;

fn median_ms(mut f: impl FnMut()) -> f64 {
    let mut t: Vec<f64> = (0..7)
        .map(|_| {
            let s = Instant::now();
            f();
            s.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    t.sort_by(|a, b| a.partial_cmp(b).unwrap());
    t[3]
}

/// Single-thread instruction throughput, in instructions per nanosecond, from 8 independent chains
/// (enough to hide latency). Compare `madd_add` with `fma`: one madd + add is 16 int MACs, one FMA
/// is 8 f32 MACs.
pub fn instruction_rates() {
    use std::arch::is_x86_feature_detected as has;
    if !(has!("avx2") && has!("fma")) {
        return;
    }
    if has!("avx512f") && has!("avx512bw") && has!("avx512vl") && has!("avx512vnni") {
        // 12 chains like the tile; `per_ns` counts `vpdpbusd` (16 lanes x 4 MACs each).
        let steps: [(&str, unsafe fn(usize) -> i64); 3] =
            [("z_bcst_xor_dpbusd", wide_dot::<0>), ("z_bcst_dpbusd", wide_dot::<1>), ("z_dpbusd_m32bcst", wide_dot::<2>)];
        for (name, f) in steps {
            // SAFETY: the AVX-512 features are present (checked above).
            let ns = median_ms(|| {
                std::hint::black_box(unsafe { f(WIDE_ITERS) });
            }) * 1e6;
            println!("Q8_PROBE {{\"shape\":\"instr\",\"kernel\":\"{name}\",\"threads\":1,\"per_ns\":{:.3}}}", (WIDE_ITERS * 12) as f64 / ns);
        }
    }
    const ITERS: usize = 20_000_000;
    let probes: [(&str, unsafe fn(usize) -> i64); 4] =
        [("madd_add", madd_add), ("madd_only", madd_only), ("cvt_i8_i16_load", cvt_load), ("fma_f32", fma_f32)];
    for (name, f) in probes {
        // SAFETY: avx2 and fma are present (checked above).
        let ns = median_ms(|| {
            std::hint::black_box(unsafe { f(ITERS) });
        }) * 1e6;
        println!("Q8_PROBE {{\"shape\":\"instr\",\"kernel\":\"{name}\",\"threads\":1,\"per_ns\":{:.3}}}", (ITERS * 8) as f64 / ns);
    }
}

#[target_feature(enable = "avx2,fma")]
unsafe fn madd_add(iters: usize) -> i64 {
    use std::arch::x86_64::*;
    let w = _mm256_set1_epi16(std::hint::black_box(3));
    let a = _mm256_set1_epi16(std::hint::black_box(5));
    let mut s = [_mm256_setzero_si256(); 8];
    for _ in 0..iters {
        for v in s.iter_mut() {
            *v = _mm256_add_epi32(*v, _mm256_madd_epi16(w, a));
        }
    }
    let t = s.iter().fold(_mm256_setzero_si256(), |x, y| _mm256_add_epi32(x, *y));
    _mm256_extract_epi64::<0>(t)
}

#[target_feature(enable = "avx2,fma")]
unsafe fn madd_only(iters: usize) -> i64 {
    use std::arch::x86_64::*;
    let a = _mm256_set1_epi16(std::hint::black_box(1));
    let mut s = [_mm256_set1_epi16(1); 8];
    for _ in 0..iters {
        for v in s.iter_mut() {
            // Chained through `v` so the 8 chains stay live; the values stay small.
            *v = _mm256_madd_epi16(*v, a);
        }
    }
    let t = s.iter().fold(_mm256_setzero_si256(), |x, y| _mm256_add_epi32(x, *y));
    _mm256_extract_epi64::<0>(t)
}

#[target_feature(enable = "avx2,fma")]
unsafe fn cvt_load(iters: usize) -> i64 {
    use std::arch::x86_64::*;
    let buf = [1i8; 256];
    let mut s = _mm256_setzero_si256();
    for i in 0..iters {
        let p = buf.as_ptr().add((i & 7) * 16);
        for j in 0..8 {
            let v = _mm256_cvtepi8_epi16(_mm_loadu_si128(p.add(j * 16 % 128).cast()));
            s = _mm256_or_si256(s, v);
        }
    }
    _mm256_extract_epi64::<0>(s)
}

#[target_feature(enable = "avx2,fma")]
unsafe fn fma_f32(iters: usize) -> i64 {
    use std::arch::x86_64::*;
    let a = _mm256_set1_ps(std::hint::black_box(0.999));
    let b = _mm256_set1_ps(std::hint::black_box(1e-3));
    let mut s = [_mm256_setzero_ps(); 8];
    for _ in 0..iters {
        for v in s.iter_mut() {
            *v = _mm256_fmadd_ps(*v, a, b);
        }
    }
    let t = s.iter().fold(_mm256_setzero_ps(), |x, y| _mm256_add_ps(x, *y));
    _mm256_cvtss_f32(t) as i64
}

const WIDE_ITERS: usize = 10_000_000;

/// 12 dot-product chains over L1 data. `STEP` 0: broadcast a 4-byte group, xor, `vpdpbusd` (the
/// shipped step). 1: broadcast, `vpdpbusd`. 2: `vpdpbusd` with the group as its broadcast operand.
#[target_feature(enable = "avx512f,avx512bw,avx512vl,avx512vnni")]
unsafe fn wide_dot<const STEP: u8>(iters: usize) -> i64 {
    use std::arch::x86_64::*;
    let rows = [3u8; 12 * 64];
    let p = std::hint::black_box(rows.as_ptr());
    let w = _mm512_set1_epi8(std::hint::black_box(3));
    let flip = _mm512_set1_epi32(0x8080_8080_u32 as i32);
    let mut s = [_mm512_setzero_si512(); 12];
    for i in 0..iters {
        let at = (i & 15) * 4;
        for (r, v) in s.iter_mut().enumerate() {
            let a = _mm512_set1_epi32(p.add(r * 64 + at).cast::<i32>().read_unaligned());
            *v = match STEP {
                0 => _mm512_dpbusd_epi32(*v, _mm512_xor_si512(a, flip), w),
                1 => _mm512_dpbusd_epi32(*v, a, w),
                _ => _mm512_dpbusd_epi32(*v, w, a),
            };
        }
    }
    let t = s.iter().fold(_mm512_setzero_si512(), |x, y| _mm512_add_epi32(x, *y));
    _mm512_reduce_add_epi32(t) as i64
}
