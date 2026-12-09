//! Gates for the q8 path: kernel exactness against the portable tile, quantizer math, file
//! checks and workspace reuse. Model-free unless a test says otherwise.

mod kernel_exactness;

/// Deterministic xorshift64* stream for the exactness inputs.
pub(super) struct Rng(u64);

impl Rng {
    pub(super) fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub(super) fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A code in -127..=127.
    pub(super) fn code(&mut self) -> i8 {
        ((self.next() >> 33) % 255) as i32 as i8 - 127
    }

    /// A positive scale, about 1e-4 to 1e-1, with every 7th one exactly 0.0.
    pub(super) fn scale(&mut self) -> f32 {
        let r = self.next() >> 33;
        if r % 7 == 0 {
            0.0
        } else {
            1e-4 * (1.0 + (r % 1000) as f32)
        }
    }
}
