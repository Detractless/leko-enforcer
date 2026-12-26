//! Reads a Hugging Face model answer as untrusted text and picks the one file to download: a
//! plain `.gguf` name with a checksum and a size, never a vision helper (mmproj) or a split file.
//! Q4_K_M is preferred, else the largest file that fits. A file may use at most 40 percent of the
//! Mac's memory, and 1000 MB of disk must stay free after it.

use leko_core::model_catalog::{local_entry, RESERVE_MB};
use serde_json::Value;

use super::mac_limits;
use crate::fail::Fail;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub commit: String,
    pub file: String,
    pub bytes: u64,
    pub sha256: String,
}

/// True for a part of a split file: the name ends in `-00001-of-00004.gguf` (five digits each).
fn is_split(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let Some(stem) = lower.strip_suffix(".gguf") else { return false };
    let b = stem.as_bytes();
    let n = b.len();
    n > 15 && b[n - 15] == b'-' && b[n - 14..n - 9].iter().all(u8::is_ascii_digit) && &b[n - 9..n - 5] == b"-of-" && b[n - 5..].iter().all(u8::is_ascii_digit)
}

fn name_of(sibling: &Value) -> Option<&str> { sibling.get("rfilename").and_then(Value::as_str) }

fn size_of(sibling: &Value) -> Option<u64> {
    sibling.get("lfs").and_then(|l| l.get("size")).and_then(Value::as_u64).or_else(|| sibling.get("size").and_then(Value::as_u64))
}

/// A name that tries to leave the model's own folder.
fn is_path_trick(name: &str) -> bool { name.contains("..") || name.starts_with('/') || name.contains('\\') }

/// The `.gguf` files of an answer that are not helpers: a helper is named imatrix or mmproj, or has
/// a known size under 5 percent of the largest model file (parts included, measured before any filter).
fn real_files(siblings: &[Value]) -> Vec<&Value> {
    let ggufs: Vec<&Value> = siblings.iter().filter(|s| name_of(s).is_some_and(|n| n.to_ascii_lowercase().ends_with(".gguf"))).collect();
    let plain = |n: &str| { let l = n.to_ascii_lowercase(); !l.contains("imatrix") && !l.contains("mmproj") };
    let largest = ggufs.iter().filter(|s| name_of(s).is_some_and(|n| plain(n) && !is_path_trick(n))).filter_map(|s| size_of(s)).max().unwrap_or(0);
    ggufs.into_iter().filter(|s| name_of(s).is_some_and(plain) && size_of(s).is_none_or(|b| b > 0 && b.saturating_mul(20) >= largest)).collect()
}

/// True when the model has GGUF files and, helpers set aside, every one of them is a part of a split file.
pub fn only_parts(model: &Value) -> bool {
    let siblings = model.get("siblings").and_then(Value::as_array).cloned().unwrap_or_default();
    let real = real_files(&siblings);
    !real.is_empty() && real.iter().all(|s| name_of(s).is_some_and(is_split))
}

fn candidate(sibling: &Value) -> Option<(String, u64, String)> {
    let name = sibling.get("rfilename")?.as_str()?;
    if !local_entry::is_gguf_name(name) { return None; }
    let lfs = sibling.get("lfs")?;
    let sha = lfs.get("sha256")?.as_str()?.to_ascii_lowercase();
    let bytes = lfs.get("size").and_then(Value::as_u64).or_else(|| sibling.get("size").and_then(Value::as_u64))?;
    let ok = bytes > 0 && sha.len() == 64 && sha.chars().all(|c| c.is_ascii_hexdigit());
    ok.then(|| (name.to_string(), bytes, sha))
}

/// Picks the file. `memory` and `free` are in bytes.
pub fn pick(answer: &Value, memory: u64, free: u64) -> Result<Pick, Fail> {
    if matches!(answer.get("gated"), Some(Value::String(_)) | Some(Value::Bool(true))) || answer.get("private").and_then(Value::as_bool) == Some(true) {
        return Err(Fail::new("gated", "that model needs a login on Hugging Face, so it cannot be added here"));
    }
    let commit = answer.get("sha").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
    if commit.len() != 40 || !commit.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(Fail::new("bad_answer", "Hugging Face gave an answer that cannot be used"));
    }
    let siblings = answer.get("siblings").and_then(Value::as_array).cloned().unwrap_or_default();
    let ggufs = real_files(&siblings);
    let whole: Vec<(String, u64, String)> = ggufs.iter().filter_map(|s| candidate(s)).filter(|(n, _, _)| !is_split(n)).collect();
    if whole.is_empty() {
        let split = ggufs.iter().any(|s| name_of(s).is_some_and(is_split));
        return Err(if split { Fail::new("split_files", "that model comes in several parts, which this app cannot use") } else { Fail::new("no_gguf", "that model has no GGUF file this app can use") });
    }
    let smallest = |files: &[&(String, u64, String)]| files.iter().map(|f| f.1).min();
    let fits_memory: Vec<&(String, u64, String)> = whole.iter().filter(|(_, b, _)| mac_limits::fits_memory(*b, memory)).collect();
    if fits_memory.is_empty() { return Err(mac_limits::over_memory().with_bytes(smallest(&whole.iter().collect::<Vec<_>>()))); }
    let reserve = RESERVE_MB * 1_000_000;
    let fits_disk: Vec<&&(String, u64, String)> = fits_memory.iter().filter(|(_, b, _)| free >= *b + reserve).collect();
    if fits_disk.is_empty() { return Err(Fail::new("no_room", "there is not enough free space on this Mac for that model").with_bytes(smallest(&fits_memory))); }
    let best = fits_disk.iter().find(|(n, _, _)| n.to_ascii_lowercase().contains("q4_k_m")).copied().or_else(|| fits_disk.iter().max_by_key(|(_, b, _)| *b).copied()).unwrap();
    Ok(Pick { commit, file: best.0.clone(), bytes: best.1, sha256: best.2.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const COMMIT: &str = "89abcdef0123456789abcdef0123456789abcdef";
    const GB: u64 = 1_000_000_000;

    fn file(name: &str, size: u64) -> Value { json!({ "rfilename": name, "size": size, "lfs": { "sha256": SHA, "size": size } }) }
    fn answer(files: Vec<Value>) -> Value { json!({ "sha": COMMIT, "gated": false, "siblings": files }) }

    #[test]
    fn q4_k_m_wins_then_the_largest_that_fits_and_helpers_and_parts_are_skipped() {
        let a = answer(vec![file("m-Q8_0.gguf", 3 * GB), file("m-Q4_K_M.gguf", 2 * GB), file("mmproj-m.gguf", GB / 10), file("big-00001-of-00003.gguf", GB), file("readme.md", 10)]);
        let p = pick(&a, 16 * GB, 100 * GB).unwrap();
        assert_eq!((p.file.as_str(), p.bytes, p.commit.as_str()), ("m-Q4_K_M.gguf", 2 * GB, COMMIT));
        let b = answer(vec![file("m-Q8_0.gguf", 3 * GB), file("m-Q2_K.gguf", GB)]);
        assert_eq!(pick(&b, 16 * GB, 100 * GB).unwrap().file, "m-Q8_0.gguf");
        assert_eq!(pick(&b, 5 * GB, 100 * GB).unwrap().file, "m-Q2_K.gguf", "3 GB is over 40 percent of 5 GB");
        assert_eq!(pick(&b, 16 * GB, 3 * GB + 500_000_000).unwrap().file, "m-Q2_K.gguf", "the disk reserve counts");
        // An 8 GB version that does not fit leaves the fitting 2 GB one on offer; the helper is skipped.
        let c = answer(vec![file("m-Q8_0.gguf", 8 * GB), file("m-Q3_K.gguf", 2 * GB), file("m.imatrix.gguf", GB / 100)]);
        assert_eq!(pick(&c, 16 * GB, 100 * GB).unwrap().file, "m-Q3_K.gguf");
        assert_eq!(pick(&c, 16 * GB, 2 * GB + 500_000_000).unwrap_err().why, "no_room", "the helper is not offered in its place");
    }

    #[test]
    fn each_refusal_has_its_own_code() {
        let why = |a: Value, mem: u64, free: u64| pick(&a, mem, free).unwrap_err().why;
        assert_eq!(why(answer(vec![file("a.bin", GB)]), 16 * GB, 100 * GB), "no_gguf");
        assert_eq!(why(answer(vec![file("mmproj-a.gguf", GB)]), 16 * GB, 100 * GB), "no_gguf");
        assert_eq!(why(answer(vec![file("a-00001-of-00002.gguf", GB), file("a-00002-of-00002.gguf", GB)]), 16 * GB, 100 * GB), "split_files");
        assert_eq!(why(answer(vec![file("a.gguf", 8 * GB)]), 16 * GB, 100 * GB), "no_memory");
        assert_eq!(why(answer(vec![file("a.gguf", 2 * GB)]), 16 * GB, 2 * GB), "no_room");
        let mut gated = answer(vec![file("a.gguf", GB)]);
        gated["gated"] = json!("manual");
        assert_eq!(why(gated, 16 * GB, 100 * GB), "gated");
        let mut odd = answer(vec![file("a.gguf", GB)]);
        odd["sha"] = json!("main");
        assert_eq!(why(odd, 16 * GB, 100 * GB), "bad_answer");
        let no_sum = json!({ "sha": COMMIT, "siblings": [{ "rfilename": "a.gguf", "size": 5 }] });
        assert_eq!(why(no_sum, 16 * GB, 100 * GB), "no_gguf");
        assert_eq!(why(answer(vec![file("../a.gguf", GB)]), 16 * GB, 100 * GB), "no_gguf");
        for bad in ["/a.gguf", "..\\a.gguf", "x/../a.gguf", "sub\\a.gguf"] {
            assert_eq!(why(answer(vec![file(bad, GB)]), 16 * GB, 100 * GB), "no_gguf", "{bad}");
        }
        // A trick name beside a good file is never the pick, and never makes the good file a helper.
        let mixed = answer(vec![file("../huge.gguf", 90 * GB), file("a.gguf", GB)]);
        assert_eq!(pick(&mixed, 16 * GB, 100 * GB).unwrap().file, "a.gguf");
        let sized = |size: Value| json!({ "rfilename": "a.gguf", "lfs": { "sha256": SHA, "size": size } });
        assert_eq!(why(answer(vec![sized(json!(0))]), 16 * GB, 100 * GB), "no_gguf");
        assert_eq!(why(answer(vec![sized(Value::Null)]), 16 * GB, 100 * GB), "no_gguf");
        let no_sha = json!({ "rfilename": "a.gguf", "size": GB, "lfs": { "size": GB } });
        assert_eq!(why(answer(vec![no_sha]), 16 * GB, 100 * GB), "no_gguf");
    }

    #[test]
    fn a_helper_file_never_stands_in_for_a_model_that_does_not_fit() {
        let sizes = [("x-Q4_K_M.gguf", 6_327_738_208u64), ("x-Q6_K.gguf", 7_760_248_672), ("x-Q8_0.gguf", 9_573_973_632), ("x.imatrix.gguf", 10_735_008)];
        let a = answer(sizes.iter().map(|(n, b)| file(n, *b)).collect());
        // Memory passes only Q4_K_M, the disk fails it: no helper is offered.
        let e = pick(&a, 16 * GB, 6_859_000_000).unwrap_err();
        assert_eq!((e.why, e.bytes), ("no_room", Some(6_327_738_208)));
        let e = pick(&a, 4 * GB, 100 * GB).unwrap_err();
        assert_eq!((e.why, e.bytes), ("no_memory", Some(6_327_738_208)));
        // A place with helpers only offers nothing.
        let only = answer(vec![file("x.imatrix.gguf", 10_735_008), file("mmproj-x.gguf", GB)]);
        assert_eq!(pick(&only, 16 * GB, 100 * GB).unwrap_err().why, "no_gguf");
        // A small file is a helper even without the name.
        let small = answer(vec![file("x-Q8_0.gguf", 8 * GB), file("x-extra.gguf", 100_000_000)]);
        assert_eq!(pick(&small, 32 * GB, 3 * GB).unwrap_err().bytes, Some(8 * GB));
    }

    #[test]
    fn a_name_with_of_in_it_is_not_a_part_and_numbered_names_are() {
        assert!(is_split("Maya-L/NAME-IQ3_S-00001-of-00004.gguf"));
        assert!(!is_split("lord-of-the-rings-Q4.gguf"));
        assert!(!is_split("model-of-experts-00001.gguf"));
        assert!(!is_split("a-1-of-4.gguf"));
        assert!(only_parts(&answer(vec![file("a-00001-of-00002.gguf", GB), file("a-00002-of-00002.gguf", GB)])));
        assert!(!only_parts(&answer(vec![file("mix-of-experts.gguf", GB)])));
    }
}
