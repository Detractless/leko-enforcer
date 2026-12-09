//! aarch64 `dotprod` q8 tile. Stub until builder M fills `tile`.

use super::super::kernel_choice::Q8Kernel;
use super::TileEntry;

pub const ENTRY: TileEntry = TileEntry { kernel: Q8Kernel::Dotprod, mr: 4, ready: false, detected, tile: None };

/// True when the CPU supports `dotprod`.
#[cfg(target_arch = "aarch64")]
pub fn detected() -> bool {
    std::arch::is_aarch64_feature_detected!("dotprod")
}

#[cfg(not(target_arch = "aarch64"))]
pub fn detected() -> bool {
    false
}
