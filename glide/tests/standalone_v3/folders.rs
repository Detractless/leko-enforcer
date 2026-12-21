//! Test model folders for the v3 standalone tests. Model files come from the lab folder named by
//! `LEKO_GLIDE_Q8_GATES_DIR`; each test builds its own folder in the system temp folder, linking
//! the big weights files and copying the small ones, so nothing in the lab or live folder changes.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const ENV: &str = "LEKO_GLIDE_Q8_GATES_DIR";
pub const FP16: &str = "glide-0.4b-fp16.glidem";
pub const Q8: &str = "glide-0.4b-fp16.glidem-q8";
pub const NOT_RUN: &str = "NOT RUN: no GLiDE model folder";
const SMALL: [&str; 2] = ["tokenizer.json", "decision_config.json"];

/// The live Leko model folder, which no test may open or change.
pub fn live_models() -> PathBuf {
    let live = Path::new(&std::env::var("HOME").expect("HOME")).join("Library/Application Support/Leko/models");
    live.canonicalize().unwrap_or(live)
}

/// Panics when `dir` is inside the live model folder.
pub fn refuse_live(dir: &Path, what: &str) {
    let real = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    assert!(!real.starts_with(live_models()), "{what} {} is inside the live model folder; refusing to run", real.display());
}

/// The lab folder, or `None` (after printing the NOT RUN line) when the variable is not set.
pub fn lab() -> Option<PathBuf> {
    let Some(var) = std::env::var_os(ENV).filter(|v| !v.is_empty()) else {
        println!("{NOT_RUN}");
        return None;
    };
    let dir = PathBuf::from(var);
    refuse_live(&dir, ENV);
    let dir = dir.canonicalize().unwrap_or_else(|e| panic!("{ENV} {}: {e}", dir.display()));
    Some(dir)
}

/// A file the lab must hold; a missing one fails the test.
pub fn need(path: PathBuf) -> PathBuf {
    assert!(path.exists(), "the lab folder is missing {}", path.display());
    path
}

/// The version 3 q8 file made by the last queue.
pub fn v3_file(lab: &Path) -> PathBuf {
    need(lab.join("self-contained").join(Q8))
}

/// The version 2 q8 file that sits next to the FP16 file in the lab.
pub fn v2_file(lab: &Path) -> PathBuf {
    need(lab.join(Q8))
}

/// A fresh empty test folder in the system temp folder.
pub fn temp_folder(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("leko-standalone-v3-{}-{label}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("make the test folder");
    refuse_live(&dir, "the test folder");
    dir
}

/// What goes into a test folder besides the tokenizer and decision config.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Weights {
    None,
    V3Only,
    V3WithFp16,
    V2WithFp16,
    Fp16Only,
}

/// Builds a test folder: the small files copied, the lab's old style `manifest.json` copied
/// (when `manifest`), the weights linked and the Metal shader archive copied (when `shader`).
pub fn build(lab: &Path, label: &str, weights: Weights, manifest: bool, shader: bool) -> PathBuf {
    let dir = temp_folder(label);
    for name in SMALL {
        fs::copy(need(lab.join(name)), dir.join(name)).expect("copy a small file");
    }
    if manifest {
        fs::copy(need(lab.join("manifest.json")), dir.join("manifest.json")).expect("copy manifest");
    }
    let (q8, fp16) = match weights {
        Weights::None => (None, false),
        Weights::V3Only => (Some(v3_file(lab)), false),
        Weights::V3WithFp16 => (Some(v3_file(lab)), true),
        Weights::V2WithFp16 => (Some(v2_file(lab)), true),
        Weights::Fp16Only => (None, true),
    };
    if let Some(src) = q8 {
        std::os::unix::fs::symlink(&src, dir.join(Q8)).expect("link the q8 file");
    }
    if fp16 {
        std::os::unix::fs::symlink(need(lab.join(FP16)), dir.join(FP16)).expect("link the fp16 file");
    }
    if shader {
        for entry in fs::read_dir(lab).expect("list the lab").flatten() {
            if entry.file_name().to_string_lossy().ends_with(".metallib_archive") {
                fs::copy(entry.path(), dir.join(entry.file_name())).expect("copy the shader archive");
            }
        }
    }
    dir
}

/// The common setup: a v3-only folder with the old manifest and the shader archive.
pub fn v3_only(lab: &Path, label: &str) -> PathBuf {
    build(lab, label, Weights::V3Only, true, true)
}

/// A tiny folder with no real weights: a manifest, two empty small files and a q8 file that is
/// only the fixed header of `version`. Enough for every check made before the weights are read,
/// so it needs no lab folder.
pub fn stub_folder(label: &str, version: u32) -> PathBuf {
    let dir = temp_folder(label);
    let mut q8 = [0u8; 256];
    q8[..8].copy_from_slice(b"GLIDEQ82");
    q8[8..12].copy_from_slice(&version.to_le_bytes());
    q8[32..40].copy_from_slice(&256u64.to_le_bytes());
    fs::write(dir.join(Q8), q8).expect("write the q8 header");
    let entry = |bytes: usize| format!(r#"{{"role":"stub","bytes":{bytes},"sha256":""}}"#);
    for name in SMALL {
        fs::write(dir.join(name), "{}").expect("write a small file");
    }
    let manifest = format!(
        r#"{{"format_version":1,"model_name":"glide-0.4b","selected_variant":"msi_fp16","files":{{"{FP16}":{},"{}":{},"{}":{}}}}}"#,
        entry(1),
        SMALL[0],
        entry(2),
        SMALL[1],
        entry(2),
    );
    fs::write(dir.join("manifest.json"), manifest).expect("write the manifest");
    dir
}

/// Every entry's name, size and change time under `dir` (links are not followed).
pub fn snapshot(dir: &Path) -> Vec<(String, u64, Option<SystemTime>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(list) = fs::read_dir(&d) else { continue };
        for entry in list.flatten() {
            let Ok(meta) = entry.path().symlink_metadata() else { continue };
            if meta.is_dir() {
                stack.push(entry.path());
            }
            out.push((entry.path().display().to_string(), meta.len(), meta.modified().ok()));
        }
    }
    out.sort();
    out
}

/// Every file name and its bytes directly in `dir`, for small test folders.
pub fn names_and_bytes(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<(String, Vec<u8>)> = fs::read_dir(dir)
        .expect("list")
        .flatten()
        .map(|e| (e.file_name().to_string_lossy().into_owned(), fs::read(e.path()).unwrap_or_default()))
        .collect();
    out.sort();
    out
}

/// The file names directly in `dir`, sorted.
pub fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir).expect("list").flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}
