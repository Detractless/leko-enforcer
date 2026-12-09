//! Thread count for `--threads physical|all|N` and the CPU name and features for the reports.

use std::collections::BTreeSet;
use std::process::Command;

/// What `--threads` asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadChoice {
    Physical,
    All,
    Count(usize),
}

impl ThreadChoice {
    /// `physical`, `all`, or a whole number of 1 or more.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "physical" => Some(Self::Physical),
            "all" => Some(Self::All),
            other => other.parse::<usize>().ok().filter(|&n| n >= 1).map(Self::Count),
        }
    }

    fn label(&self) -> String {
        match self {
            Self::Physical => "physical".to_string(),
            Self::All => "all".to_string(),
            Self::Count(n) => n.to_string(),
        }
    }
}

/// The thread count asked for and the one the rayon pool really runs with.
pub struct Threads {
    pub requested: String,
    pub used: usize,
    pub logical: usize,
    pub physical: Option<usize>,
}

impl Threads {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "requested": self.requested,
            "used": self.used,
            "logical_cpus": self.logical,
            "physical_cores": self.physical,
        })
    }
}

/// Size the global rayon pool once. A count above the logical CPUs is cut to that number, and an
/// unreadable physical-core count falls back to the logical count; both say so on stderr.
pub fn apply_threads(choice: ThreadChoice) -> Result<Threads, String> {
    let logical = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let physical = physical_cores().filter(|&n| n >= 1 && n <= logical);
    let wanted = match choice {
        ThreadChoice::All => logical,
        ThreadChoice::Physical => physical.unwrap_or_else(|| {
            eprintln!("glide-cpu-bench: physical core count not readable, using all {logical} logical CPUs");
            logical
        }),
        ThreadChoice::Count(n) if n > logical => {
            eprintln!("glide-cpu-bench: --threads {n} is more than the {logical} logical CPUs, using {logical}");
            logical
        }
        ThreadChoice::Count(n) => n,
    };
    rayon::ThreadPoolBuilder::new()
        .num_threads(wanted)
        .build_global()
        .map_err(|e| format!("could not size the thread pool: {e}"))?;
    Ok(Threads {
        requested: choice.label(),
        used: rayon::current_num_threads(),
        logical,
        physical,
    })
}

fn command_stdout(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Physical cores: `/proc/cpuinfo` on Linux, `sysctl` on macOS, `NumberOfCores` on Windows.
fn physical_cores() -> Option<usize> {
    if cfg!(target_os = "linux") {
        let text = std::fs::read_to_string("/proc/cpuinfo").ok()?;
        let mut cores = BTreeSet::new();
        let (mut package, mut core) = (String::new(), None);
        for line in text.lines().chain(std::iter::once("")) {
            let mut parts = line.splitn(2, ':');
            let key = parts.next().unwrap_or("").trim();
            let value = parts.next().unwrap_or("").trim();
            match key {
                "physical id" => package = value.to_string(),
                "core id" => core = Some(value.to_string()),
                "" => {
                    if let Some(id) = core.take() {
                        cores.insert((std::mem::take(&mut package), id));
                    }
                }
                _ => {}
            }
        }
        (!cores.is_empty()).then_some(cores.len())
    } else if cfg!(target_os = "macos") {
        command_stdout("sysctl", &["-n", "hw.physicalcpu"])?.parse().ok()
    } else if cfg!(target_os = "windows") {
        let script = "(Get-CimInstance Win32_Processor | Measure-Object -Property NumberOfCores -Sum).Sum";
        command_stdout("powershell", &["-NoProfile", "-Command", script])?.parse().ok()
    } else {
        None
    }
}

/// CPU name plus the five features the x86 kernel plan cares about. All false off x86_64.
pub fn cpu_json() -> serde_json::Value {
    let (name, [avx2, avx_vnni, avx512, avx512_vnni, fma, f16c]) = name_and_features();
    serde_json::json!({
        "name": name,
        "arch": std::env::consts::ARCH,
        "os": std::env::consts::OS,
        "avx2": avx2,
        "avx_vnni": avx_vnni,
        "avx512": avx512,
        "avx512_vnni": avx512_vnni,
        "fma": fma,
        "f16c": f16c,
        "gemm": leko_glide::msi::active_gemm_kernel().name(),
        "ops": leko_glide::msi::active_ops_kernel().name(),
        "gemm_q8": leko_glide::msi::gemm_q8::active_q8_kernel().name(),
    })
}

#[cfg(target_arch = "x86_64")]
fn name_and_features() -> (String, [bool; 6]) {
    use std::arch::x86_64::__cpuid_count;
    #[allow(unused_unsafe)]
    let leaf = |l: u32, s: u32| unsafe { __cpuid_count(l, s) };
    let mut bytes: Vec<u8> = Vec::new();
    if leaf(0x8000_0000, 0).eax >= 0x8000_0004 {
        for l in [0x8000_0002_u32, 0x8000_0003_u32, 0x8000_0004_u32] {
            let r = leaf(l, 0);
            for reg in [r.eax, r.ebx, r.ecx, r.edx] {
                bytes.extend_from_slice(&reg.to_le_bytes());
            }
        }
    }
    bytes.retain(|&b| b != 0);
    let name = String::from_utf8_lossy(&bytes).trim().to_string();
    let avx = std::arch::is_x86_feature_detected!("avx");
    let avx512 = std::arch::is_x86_feature_detected!("avx512f");
    let has_leaf7 = leaf(0, 0).eax >= 7;
    let leaf7 = leaf(7, 0);
    // AVX-VNNI is leaf 7 subleaf 1 EAX bit 4; AVX512-VNNI is leaf 7 subleaf 0 ECX bit 11.
    let avx_vnni = avx && has_leaf7 && leaf7.eax >= 1 && (leaf(7, 1).eax >> 4) & 1 == 1;
    let avx512_vnni = avx512 && has_leaf7 && (leaf7.ecx >> 11) & 1 == 1;
    let features = [
        std::arch::is_x86_feature_detected!("avx2"),
        avx_vnni,
        avx512,
        avx512_vnni,
        std::arch::is_x86_feature_detected!("fma"),
        std::arch::is_x86_feature_detected!("f16c"),
    ];
    (name, features)
}

#[cfg(not(target_arch = "x86_64"))]
fn name_and_features() -> (String, [bool; 6]) {
    let name = if cfg!(target_os = "macos") {
        command_stdout("sysctl", &["-n", "machdep.cpu.brand_string"])
    } else {
        None
    };
    (name.unwrap_or_else(|| "unknown".to_string()), [false; 6])
}
