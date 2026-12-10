//! Model folders that hold only the self-contained version 3 q8 file. Real-model tests take their
//! files from `LEKO_GLIDE_Q8_GATES_DIR` (see folders.rs) and print one NOT RUN line without it.

mod commands;
mod folders;
mod layout;

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use commands::providers;
use folders::{build, lab, live_models, names_and_bytes, need, snapshot, temp_folder, v3_file, v3_only, Weights, ENV, FP16, NOT_RUN, Q8};
use leko_glide::{
    custom_rule_request, model_file_to_open, validate_model_dir_for, choose_model_file, DecisionError, ExecutionProvider, GlideConfig,
    GlideEngine, Scorer,
};

const PAGES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/facts_blob_regression_pages.json");

fn ep(name: &str) -> ExecutionProvider {
    ExecutionProvider::parse(name).expect("a known provider")
}

fn open(dir: &Path, provider: &str) -> Result<Arc<GlideEngine>, DecisionError> {
    GlideEngine::open(GlideConfig {
        model_dir: Some(dir.to_path_buf()),
        model_filename: None,
        execution_provider: ep(provider),
        idle_timeout: None,
        keep_model_warm: false,
        verify_sha256: false,
        intra_threads: 4,
    })
}

fn open_err(dir: &Path, provider: &str) -> String {
    match open(dir, provider) {
        Ok(_) => panic!("{provider}: {} must be refused", dir.display()),
        Err(e) => e.to_string(),
    }
}

/// The twelve recorded verdict cases as (page text, rule).
fn pages() -> Vec<(String, String)> {
    let v: serde_json::Value = serde_json::from_slice(&fs::read(PAGES).expect("pages")).expect("parse pages");
    let pages: Vec<(String, String)> = v
        .as_array()
        .expect("a list")
        .iter()
        .map(|p| (p["text"].as_str().expect("text").to_string(), p["rule"].as_str().expect("rule").to_string()))
        .collect();
    assert_eq!(pages.len(), 12, "twelve recorded verdict cases");
    pages
}

/// Each page's verdict and the exact bits of every probability.
fn answers(engine: &GlideEngine, pages: &[(String, String)]) -> Vec<(String, Vec<(String, u64)>)> {
    pages
        .iter()
        .map(|(text, rule)| {
            let r = engine.score_choice(&custom_rule_request(text, rule)).expect("score");
            (r.predicted, r.probabilities.into_iter().map(|(k, p)| (k, p.to_bits())).collect())
        })
        .collect()
}

fn loaded_kind(engine: &GlideEngine) -> &'static str {
    engine.ensure_loaded().expect("load the model");
    engine.msi_weights_kind().expect("an MSI session")
}

#[test]
fn a_folder_with_only_the_v3_q8_file_opens_and_gives_the_same_answers_on_metal_and_cpu() {
    println!("a folder with only the v3 q8 file opens and gives the same answers on metal and cpu");
    let Some(lab) = lab() else { return };
    let pages = pages();
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        assert!(providers().contains(&"metal"), "Apple silicon must check Metal too");
    }
    for provider in providers() {
        // No shader archive in the v3-only folder: on Metal the session builds it there.
        let alone = build(&lab, &format!("alone-{provider}"), Weights::V3Only, true, false);
        let both = build(&lab, &format!("both-{provider}"), Weights::V3WithFp16, true, true);
        let (a, b) = (open(&alone, provider).expect("open the v3-only folder"), open(&both, provider).expect("open the two file folder"));
        assert_eq!(loaded_kind(&a), "q8", "{provider}: the v3-only folder runs the q8 weights");
        assert_eq!(loaded_kind(&b), "q8", "{provider}: the two file folder runs the q8 weights");
        assert_eq!(answers(&a, &pages), answers(&b, &pages), "{provider}: verdicts and probabilities differ bit for bit");
        drop((a, b));
        let _ = fs::remove_dir_all(alone);
        let _ = fs::remove_dir_all(both);
    }
}

#[test]
fn a_v2_q8_file_without_the_fp16_file_is_refused_and_the_fp16_file_is_named() {
    println!("a v2 q8 file without the fp16 file is refused and the fp16 file is named");
    let Some(lab) = lab() else { return };
    let v2 = build(&lab, "v2-only", Weights::V2Only, true, false);
    let needs = format!("so it needs {FP16}");
    for provider in providers() {
        let err = open_err(&v2, provider);
        assert!(err.contains("version 2") && err.contains(&needs), "{provider}: {err}");
        assert_eq!(err.lines().count(), 1, "one plain line: {err}");
    }
    let v3 = v3_only(&lab, "v3-forced-fp16");
    let forced = choose_model_file(&v3, false).expect_err("q8 turned off with only the v3 file").to_string();
    assert!(forced.contains(&needs), "the forced FP16 path names the FP16 file: {forced}");
    let out = Command::new(env!("CARGO_BIN_EXE_glide-eval-cli"))
        .args(["--model-dir", v3.to_str().expect("utf-8"), "--ep", "cpu", "--no-sha"])
        .env("LEKO_GLIDE_Q8", "off")
        .output()
        .expect("run glide-eval-cli");
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "LEKO_GLIDE_Q8=off with only the v3 file: {err}");
    assert!(err.contains(&needs), "the setting gives the same error: {err}");
    let _ = fs::remove_dir_all(v2);
    let _ = fs::remove_dir_all(v3);
}

#[test]
fn an_empty_folder_and_a_broken_v3_file_each_give_one_plain_error_and_nothing_is_changed() {
    println!("an empty folder and a broken v3 file each give one plain error and nothing is changed");
    let Some(lab) = lab() else { return };
    let empty = temp_folder("empty");
    let small = build(&lab, "small-only", Weights::None, false, false);
    let listed = build(&lab, "manifest-only", Weights::None, true, false);
    for dir in [&empty, &small, &listed] {
        let before = names_and_bytes(dir);
        let err = open_err(dir, "cpu");
        assert!(err.contains(FP16) && err.contains(Q8), "both accepted files are named: {err}");
        assert_eq!(names_and_bytes(dir), before, "{} changed", dir.display());
    }
    let mut head = vec![0u8; 1 << 20];
    std::io::Read::read_exact(&mut fs::File::open(v3_file(&lab)).expect("open v3"), &mut head).expect("read the v3 head");
    let mut magic = head.clone();
    magic[0..8].copy_from_slice(b"NOTGLIDE");
    let mut version = head.clone();
    version[8..12].copy_from_slice(&9u32.to_le_bytes());
    let cases: [(&str, Vec<u8>, &str); 5] = [
        ("empty-file", Vec::new(), "is empty"),
        ("cut-short", head[..100].to_vec(), "is cut short"),
        ("wrong-magic", magic, "wrong magic"),
        ("unknown-version", version, "unknown format version 9"),
        ("wrong-length", head.clone(), "stored length"),
    ];
    for (label, bytes, reason) in cases {
        let dir = build(&lab, label, Weights::None, true, false);
        fs::write(dir.join(Q8), bytes).expect("write the broken file");
        let before = names_and_bytes(&dir);
        for provider in providers() {
            let err = open_err(&dir, provider);
            assert!(err.contains(&dir.join(Q8).display().to_string()) && err.contains(reason), "{label} on {provider}: {err}");
            assert_eq!(err.lines().count(), 1, "one plain line: {err}");
        }
        assert_eq!(names_and_bytes(&dir), before, "{label}: the folder changed");
        let _ = fs::remove_dir_all(dir);
    }
    for dir in [empty, small, listed] {
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn an_old_manifest_still_loads_and_a_listed_q8_file_is_checked() {
    println!("an old manifest still loads and a listed q8 file is checked");
    let Some(lab) = lab() else { return };
    let dir = v3_only(&lab, "old-manifest");
    for provider in providers() {
        validate_model_dir_for(&dir, None, true, ep(provider)).expect("the old manifest loads with the v3 file");
    }
    let tampered = v3_only(&lab, "tampered-tokenizer");
    let mut tok = fs::read(tampered.join("tokenizer.json")).expect("tokenizer");
    tok.push(b' ');
    fs::write(tampered.join("tokenizer.json"), tok).expect("tamper");
    let err = validate_model_dir_for(&tampered, None, false, ep("cpu")).expect_err("a changed tokenizer").to_string();
    assert!(err.contains("tokenizer.json"), "{err}");
    let q8_len = fs::metadata(dir.join(Q8)).expect("q8").len();
    let listed = v3_only(&lab, "listed-q8");
    let with_entry = |bytes: u64| {
        let mut m: serde_json::Value = serde_json::from_slice(&fs::read(listed.join("manifest.json")).expect("m")).expect("json");
        m["files"][Q8] = serde_json::json!({"role": "msi_q8", "bytes": bytes, "sha256": "0".repeat(64)});
        fs::write(listed.join("manifest.json"), serde_json::to_vec_pretty(&m).expect("json")).expect("write manifest");
    };
    with_entry(q8_len);
    validate_model_dir_for(&listed, None, false, ep("cpu")).expect("the right size passes with checking off");
    let err = validate_model_dir_for(&listed, None, true, ep("cpu")).expect_err("a wrong SHA-256").to_string();
    assert!(err.contains(Q8) && err.contains("sha256"), "{err}");
    with_entry(q8_len + 1);
    let err = validate_model_dir_for(&listed, None, false, ep("cpu")).expect_err("a wrong size").to_string();
    assert!(err.contains(Q8) && err.contains("size"), "{err}");
    let bare = build(&lab, "no-manifest", Weights::V3Only, false, false);
    let err = open_err(&bare, "cpu");
    assert!(err.contains("manifest.json"), "{err}");
    for d in [dir, tampered, listed, bare] {
        let _ = fs::remove_dir_all(d);
    }
}

#[test]
fn glide_eval_cli_starts_and_answers_on_a_v3_only_folder_on_metal_and_cpu() {
    println!("glide eval cli starts and answers on a v3 only folder on metal and cpu");
    commands::eval_cli_on_v3_folder();
}

#[test]
fn the_bench_manifest_bench_and_parity_commands_accept_a_v3_only_folder() {
    println!("the bench manifest bench and parity commands accept a v3 only folder");
    commands::bench_commands_on_v3_folder();
}

#[test]
fn pack_q8_and_calib_stats_say_plainly_that_they_need_the_fp16_file() {
    println!("pack q8 and calib stats say plainly that they need the fp16 file");
    commands::fp16_commands_refuse_without_fp16();
}

#[test]
fn the_warm_file_is_the_file_the_loader_will_open() {
    println!("the warm file is the file the loader will open");
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("repo");
    for src in ["daemon/src/workers.rs", "voice_rs/src/main.rs"] {
        let code = fs::read_to_string(repo.join(src)).expect("read source");
        assert!(code.contains("model_file_to_open"), "{src} must take its warm file from leko_glide::model_file_to_open");
    }
    let Some(lab) = lab() else { return };
    let cases = [(Weights::V3Only, Q8), (Weights::V3WithFp16, Q8), (Weights::Fp16Only, FP16), (Weights::V2WithFp16, FP16)];
    for (i, (weights, expected)) in cases.into_iter().enumerate() {
        let dir = build(&lab, &format!("warm-{i}"), weights, true, false);
        for provider in providers() {
            let want = dir.join(expected);
            assert_eq!(model_file_to_open(&dir, ep(provider)), want, "case {i} on {provider}");
            assert_eq!(open(&dir, provider).expect("open").warm_path(), want.as_path(), "case {i} on {provider}: engine warm file");
            assert!(want.is_file(), "the warm file exists: {}", want.display());
        }
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn the_fp16_only_folder_and_the_two_file_q8_folder_still_open_as_before() {
    println!("the fp16 only folder and the two file q8 folder still open as before");
    let Some(lab) = lab() else { return };
    let page = &pages()[0];
    for (label, weights, kind) in [("fp16-only", Weights::Fp16Only, "fp16"), ("two-file", Weights::V2WithFp16, "q8")] {
        let dir = build(&lab, label, weights, true, true);
        for provider in providers() {
            let e = open(&dir, provider).expect("open");
            assert_eq!(loaded_kind(&e), kind, "{label} on {provider}");
            e.score_choice(&custom_rule_request(&page.0, &page.1)).expect("answer");
        }
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn the_live_model_folder_is_never_opened_or_changed_by_these_tests() {
    println!("the live model folder is never opened or changed by these tests");
    let me = std::env::current_exe().expect("this test binary");
    let src = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/standalone_v3/folders.rs")).expect("folders.rs");
    assert!(!src.contains(&format!("{}{}", "resolve_model_dir", "(None)")), "the tests never fall back to the default folder");
    let unset = Command::new(&me).args(["--exact", "a_v2_q8_file_without_the_fp16_file_is_refused_and_the_fp16_file_is_named", "--nocapture"]).env_remove(ENV).output().expect("run unset");
    assert!(unset.status.success() && String::from_utf8_lossy(&unset.stdout).contains(NOT_RUN), "with {ENV} unset the test prints {NOT_RUN}");
    let Some(lab) = lab() else { return };
    let live_glide = live_models().join("glide-0.4b-msi");
    let refused = Command::new(&me).args(["--exact", "the_warm_file_is_the_file_the_loader_will_open", "--nocapture"]).env(ENV, &live_glide).output().expect("run live");
    let said = format!("{}{}", String::from_utf8_lossy(&refused.stdout), String::from_utf8_lossy(&refused.stderr));
    assert!(!refused.status.success() && said.contains("inside the live model folder"), "a live {ENV} is refused: {said}");
    need(lab.join(FP16));
    let before = snapshot(&live_models());
    let all = Command::new(&me).args(["--skip", "the_live_model_folder_is_never_opened", "--test-threads", "1"]).env(ENV, &lab).output().expect("run the other tests");
    print!("{}", String::from_utf8_lossy(&all.stdout));
    assert!(all.status.success(), "the other tests: {}", String::from_utf8_lossy(&all.stderr));
    assert_eq!(snapshot(&live_models()), before, "the live model folder changed during the run");
}

#[test]
fn changed_files_keep_the_layout_rules_and_protected_paths_are_untouched() {
    println!("changed files keep the layout rules and protected paths are untouched");
    layout::check_branch();
}
