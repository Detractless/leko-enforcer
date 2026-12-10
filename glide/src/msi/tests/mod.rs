//! M1 parity tests: each faster CPU kernel against a frozen copy of the code it replaced.

mod attention_parity;
mod blocked_gemm_parity;
mod gemm_parity;
#[cfg(target_os = "macos")]
mod metal_archive;
#[cfg(target_os = "macos")]
mod metal_gemm;
mod ops_simd_parity;
mod q8_gates;
mod recorded_speed_reports;

/// Deterministic pseudo-random values in `[-scale, scale)` (xorshift64*), so runs are repeatable.
pub(super) fn seeded(n: usize, seed: u64, scale: f32) -> Vec<f32> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    (0..n)
        .map(|_| {
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            let r = x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40;
            (r as f32 / (1u64 << 24) as f32 * 2.0 - 1.0) * scale
        })
        .collect()
}
