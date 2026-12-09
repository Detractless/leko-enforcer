//! The q8 kernel is picked once, from detected CPU features only: there is no environment
//! variable, setting or flag. Order: `avx512_vnni`, `avx_vnni`, `avx2`, `dotprod`, `portable`.

use std::sync::OnceLock;

use super::layout::{MR, NR};

/// One q8 tile kernel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Q8Kernel {
    Avx512Vnni,
    AvxVnni,
    Avx2,
    Dotprod,
    Portable,
}

/// Every kernel, in choice order.
pub const ALL_Q8_KERNELS: [Q8Kernel; 5] =
    [Q8Kernel::Avx512Vnni, Q8Kernel::AvxVnni, Q8Kernel::Avx2, Q8Kernel::Dotprod, Q8Kernel::Portable];

impl Q8Kernel {
    /// The name the bench prints as `cpu.gemm_q8`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Avx512Vnni => "avx512_vnni",
            Self::AvxVnni => "avx_vnni",
            Self::Avx2 => "avx2",
            Self::Dotprod => "dotprod",
            Self::Portable => "portable",
        }
    }

    /// True when this kernel reads i16-widened activations instead of i8 codes.
    pub fn wants_wide_rows(self) -> bool {
        self == Self::Avx2
    }
}

/// The CPU features the q8 kernels need. `avx512_vnni` means `avx512vnni`, `avx512vl`,
/// `avx512bw` and `avx512f` together; `avx_vnni` means `avxvnni` with `avx2`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Q8Features {
    pub avx512_vnni: bool,
    pub avx_vnni: bool,
    pub avx2: bool,
    pub dotprod: bool,
}

/// The first kernel in choice order that the features allow.
pub fn choose_q8_kernel(f: Q8Features) -> Q8Kernel {
    if f.avx512_vnni {
        Q8Kernel::Avx512Vnni
    } else if f.avx_vnni {
        Q8Kernel::AvxVnni
    } else if f.avx2 {
        Q8Kernel::Avx2
    } else if f.dotprod {
        Q8Kernel::Dotprod
    } else {
        Q8Kernel::Portable
    }
}

/// What this CPU reports, read once.
pub fn detected_q8_features() -> Q8Features {
    static FEATURES: OnceLock<Q8Features> = OnceLock::new();
    *FEATURES.get_or_init(detect)
}

#[cfg(target_arch = "x86_64")]
fn detect() -> Q8Features {
    use std::arch::is_x86_feature_detected as has;
    let avx2 = has!("avx2");
    Q8Features {
        avx512_vnni: has!("avx512vnni") && has!("avx512vl") && has!("avx512bw") && has!("avx512f"),
        avx_vnni: avx2 && has!("avxvnni"),
        avx2,
        dotprod: false,
    }
}

#[cfg(target_arch = "aarch64")]
fn detect() -> Q8Features {
    Q8Features { dotprod: std::arch::is_aarch64_feature_detected!("dotprod"), ..Q8Features::default() }
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
fn detect() -> Q8Features {
    Q8Features::default()
}

/// True when `kernel` can run on this CPU. The portable kernel always can.
pub fn q8_kernel_supported(kernel: Q8Kernel) -> bool {
    let f = detected_q8_features();
    match kernel {
        Q8Kernel::Avx512Vnni => f.avx512_vnni,
        Q8Kernel::AvxVnni => f.avx_vnni,
        Q8Kernel::Avx2 => f.avx2,
        Q8Kernel::Dotprod => f.dotprod,
        Q8Kernel::Portable => true,
    }
}

/// The kernel this process uses, chosen once from the detected features.
pub fn active_q8_kernel() -> Q8Kernel {
    static ACTIVE: OnceLock<Q8Kernel> = OnceLock::new();
    *ACTIVE.get_or_init(|| choose_q8_kernel(detected_q8_features()))
}

/// The tile function signature every kernel shares.
pub type TileFn = unsafe fn(&[*const u8; MR], *const i8, usize, *const i32, &mut [i32; MR * NR]);

/// The tile function for `kernel`. Panics if this CPU cannot run it, so a SIMD kernel is
/// never called without its features.
pub fn tile_fn(kernel: Q8Kernel) -> TileFn {
    assert!(q8_kernel_supported(kernel), "q8 kernel {} is not supported on this CPU", kernel.name());
    match kernel {
        #[cfg(target_arch = "x86_64")]
        Q8Kernel::Avx512Vnni => super::x86_vnni::tile_avx512,
        #[cfg(target_arch = "x86_64")]
        Q8Kernel::AvxVnni => super::x86_vnni::tile_avx,
        #[cfg(target_arch = "x86_64")]
        Q8Kernel::Avx2 => super::x86_avx2::tile,
        #[cfg(target_arch = "aarch64")]
        Q8Kernel::Dotprod => super::arm_dotprod::tile,
        _ => super::portable::tile,
    }
}
