//! x86 VNNI q8 tiles (`vpdpbusd` with an xor 0x80 activation flip). Stubs until builder X fills
//! the tiles.

use super::super::kernel_choice::Q8Kernel;
use super::TileEntry;

pub const AVX512_VNNI: TileEntry =
    TileEntry { kernel: Q8Kernel::Avx512Vnni, mr: 8, ready: false, detected: detected_avx512, tile: None };
pub const AVX_VNNI: TileEntry =
    TileEntry { kernel: Q8Kernel::AvxVnni, mr: 4, ready: false, detected: detected_avx, tile: None };

/// True with `avx512f`, `avx512bw`, `avx512vl` and `avx512vnni`.
#[cfg(target_arch = "x86_64")]
pub fn detected_avx512() -> bool {
    use std::arch::is_x86_feature_detected as has;
    has!("avx512f") && has!("avx512bw") && has!("avx512vl") && has!("avx512vnni")
}

/// True with `avx2`, `fma` and `avxvnni`.
#[cfg(target_arch = "x86_64")]
pub fn detected_avx() -> bool {
    use std::arch::is_x86_feature_detected as has;
    has!("avx2") && has!("fma") && has!("avxvnni")
}

#[cfg(not(target_arch = "x86_64"))]
pub fn detected_avx512() -> bool {
    false
}

#[cfg(not(target_arch = "x86_64"))]
pub fn detected_avx() -> bool {
    false
}
