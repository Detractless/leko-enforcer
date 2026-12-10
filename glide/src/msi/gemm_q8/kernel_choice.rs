//! Which q8 tile kernel runs. The auto choice is the first registry entry that is `ready`, has a
//! tile and is detected on this CPU. The only override is the environment variable
//! `LEKO_GLIDE_Q8=<name>|off`, read once: a name forces that kernel when it can run (otherwise a
//! note goes to stderr and the auto choice stands), and `off` makes the engine skip the q8 file.

use std::sync::OnceLock;

use super::TileFn;

/// The environment variable that forces a q8 kernel or turns q8 off.
pub const Q8_ENV: &str = "LEKO_GLIDE_Q8";

/// One q8 tile kernel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Q8Kernel {
    Avx512Vnni,
    AvxVnni,
    Avx2,
    Avx2Old,
    Avx2Alt,
    Avx2Alt2,
    Dotprod,
    Portable,
}

impl Q8Kernel {
    /// The name the bench prints as `cpu.gemm_q8`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Avx512Vnni => "avx512_vnni",
            Self::AvxVnni => "avx_vnni",
            Self::Avx2 => "avx2",
            Self::Avx2Old => "avx2_old",
            Self::Avx2Alt => "avx2_alt",
            Self::Avx2Alt2 => "avx2_alt2",
            Self::Dotprod => "dotprod",
            Self::Portable => "portable",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Avx512Vnni, Self::AvxVnni, Self::Avx2, Self::Avx2Old, Self::Avx2Alt, Self::Avx2Alt2, Self::Dotprod, Self::Portable]
            .into_iter()
            .find(|k| k.name() == name)
    }

    /// True when this kernel reads i16-widened activations instead of i8 codes.
    pub fn wants_wide_rows(self) -> bool {
        matches!(self, Self::Avx2 | Self::Avx2Old | Self::Avx2Alt | Self::Avx2Alt2)
    }

    /// True when the work item widens its weight chunk to i16 scratch before the tile runs.
    pub fn widens_weights(self) -> bool {
        matches!(self, Self::Avx2 | Self::Avx2Alt | Self::Avx2Alt2)
    }

    /// Activation rows per work item (rounded up to the tile height).
    pub fn item_rows(self) -> usize {
        if matches!(self, Self::Avx2Alt | Self::Avx2Alt2) { 264 } else { 72 }
    }

    /// K blocks per widened slab.
    pub fn slab_blocks(self) -> usize {
        if self == Self::Avx2Alt { 16 } else { 4 }
    }
}

/// One registered kernel. `ready` says the auto choice may pick it; the tests run every entry
/// that has a tile and is detected, ready or not.
pub struct TileEntry {
    pub kernel: Q8Kernel,
    pub mr: usize,
    pub ready: bool,
    pub detected: fn() -> bool,
    pub tile: Option<TileFn>,
}

/// Every kernel for this CPU architecture, in priority order.
pub fn entries() -> &'static [TileEntry] {
    #[cfg(target_arch = "aarch64")]
    static ENTRIES: [TileEntry; 2] = [super::arm_dotprod::ENTRY, super::portable::ENTRY];
    #[cfg(target_arch = "x86_64")]
    static ENTRIES: [TileEntry; 7] =
        [super::x86_vnni::AVX512_VNNI, super::x86_vnni::AVX_VNNI, super::x86_avx2::ENTRY, super::x86_avx2::OLD, super::x86_avx2::ALT, super::x86_avx2::ALT2, super::portable::ENTRY];
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    static ENTRIES: [TileEntry; 1] = [super::portable::ENTRY];
    &ENTRIES
}
/// The registry entry of `kernel` on this architecture, if it has one.
pub fn entry_for(kernel: Q8Kernel) -> Option<&'static TileEntry> {
    entries().iter().find(|e| e.kernel == kernel)
}

/// True when the entry has a tile and the CPU can run it.
pub fn is_runnable(e: &TileEntry) -> bool {
    e.tile.is_some() && (e.detected)()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnvChoice {
    Auto,
    Off,
    Force(Q8Kernel),
}

fn parse_env(value: Option<&str>) -> EnvChoice {
    match value.map(str::trim) {
        None | Some("") => EnvChoice::Auto,
        Some("off") => EnvChoice::Off,
        Some(name) => match Q8Kernel::from_name(name) {
            Some(k) if entry_for(k).is_some_and(is_runnable) => EnvChoice::Force(k),
            _ => {
                eprintln!("glide: {Q8_ENV}={name} cannot run on this CPU; using the automatic q8 kernel");
                EnvChoice::Auto
            }
        },
    }
}

fn env_choice() -> EnvChoice {
    static CHOICE: OnceLock<EnvChoice> = OnceLock::new();
    *CHOICE.get_or_init(|| parse_env(std::env::var(Q8_ENV).ok().as_deref()))
}

/// True when `LEKO_GLIDE_Q8=off`: the engine does not load a q8 file.
pub fn q8_forced_off() -> bool {
    env_choice() == EnvChoice::Off
}

/// The kernel this process uses, chosen once.
pub fn active_q8_kernel() -> Q8Kernel {
    static ACTIVE: OnceLock<Q8Kernel> = OnceLock::new();
    *ACTIVE.get_or_init(|| {
        if let EnvChoice::Force(k) = env_choice() {
            return k;
        }
        entries().iter().find(|e| e.ready && is_runnable(e)).map_or(Q8Kernel::Portable, |e| e.kernel)
    })
}
