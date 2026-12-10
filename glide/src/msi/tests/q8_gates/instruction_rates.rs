//! Single-thread throughput of the instructions the plain AVX2 tile is built from (x86_64 only),
//! printed by the speed probe as `Q8_PROBE` lines with shape `instr`.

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
