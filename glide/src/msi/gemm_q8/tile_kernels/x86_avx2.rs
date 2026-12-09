//! Plain AVX2 q8 tile (exact `cvtepi8_epi16` + `madd_epi16` on widened rows). Stub until
//! builder X fills `tile`.

use super::super::kernel_choice::Q8Kernel;
use super::TileEntry;

pub const ENTRY: TileEntry = TileEntry { kernel: Q8Kernel::Avx2, mr: 4, ready: false, detected, tile: None };

/// True when the CPU has AVX2 and FMA.
#[cfg(target_arch = "x86_64")]
pub fn detected() -> bool {
    use std::arch::is_x86_feature_detected as has;
    has!("avx2") && has!("fma")
}

#[cfg(not(target_arch = "x86_64"))]
pub fn detected() -> bool {
    false
}
