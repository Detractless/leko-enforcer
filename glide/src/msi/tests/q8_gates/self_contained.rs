//! Real-model gates for the v3 self-contained `.glidem-q8` (set `LEKO_GLIDE_Q8_GATES_DIR` to a lab
//! folder, never the live one, that holds the FP16 `.glidem` (a link is fine), `tokenizer.json`,
//! `decision_config.json` and a v2 `.glidem-q8`). The tests build the other folders they need under
//! it: `fp16-only`, `self-contained` and `bad-q8`. With the variable unset every test fails.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::msi::packed_weights::TensorKind;
use crate::msi::q8_cpu::q8_pack::pack_q8_file_with;
use crate::msi::q8_cpu::q8_select::select;
use crate::msi::q8_cpu::Q8Weights;
use crate::msi::MsiSession;
use crate::website_verdict::{custom_rule_request, DEFAULT_CUSTOM_RULE_THRESHOLD};
use crate::{softmax_slice, DecisionConfig, GlideTokenizer, Prompter};

const ENV: &str = "LEKO_GLIDE_Q8_GATES_DIR";
const FP16: &str = "glide-0.4b-fp16.glidem";
const Q8: &str = "glide-0.4b-fp16.glidem-q8";
const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");
const TOLERANCE: f64 = 0.015;

#[derive(Deserialize)]
struct Page {
    domain: String,
    rule: String,
    expected: String,
    text: String,
}

#[derive(Deserialize)]
struct RefPage {
    domain: String,
    rule: String,
    text_sha256: String,
}

#[derive(Deserialize)]
struct Reference {
    pages: Vec<RefPage>,
}

struct Folders {
    two_file: PathBuf,
    fp16_only: PathBuf,
    self_contained: PathBuf,
    bad: PathBuf,
}

fn link(src: &Path, dst: &Path) {
    if dst.symlink_metadata().is_err() {
        std::os::unix::fs::symlink(src, dst).expect("link into the lab folder");
    }
}

fn copy_small(src: &Path, dst: &Path) {
    if !dst.exists() {
        fs::copy(src, dst).expect("copy a small file into the lab folder");
    }
}

/// The lab folders, made once per run. Missing q8 files are packed here (never in the live folder).
fn folders() -> &'static Folders {
    static F: OnceLock<Folders> = OnceLock::new();
    F.get_or_init(|| {
        let root = PathBuf::from(std::env::var_os(ENV).unwrap_or_else(|| panic!("{ENV} is not set: point it at the lab folder (see self_contained.rs)")));
        let root = root.canonicalize().expect("the lab folder exists");
        let live = Path::new(&std::env::var("HOME").unwrap_or_default()).join("Library/Application Support/Leko/models");
        assert!(!root.starts_with(live.canonicalize().unwrap_or(live)), "{ENV} must not be the live model folder");
        let fp16 = root.join(FP16);
        assert!(fp16.exists(), "{} is missing", fp16.display());
        if !root.join(Q8).exists() {
            pack_q8_file_with(&fp16, &root.join(Q8), &Path::new(DATA).join("q8/q8_smooth_stats.bin"), false).expect("pack v2");
        }
        let fp16_only = root.join("fp16-only");
        let sc = root.join("self-contained");
        fs::create_dir_all(&fp16_only).expect("make fp16-only");
        fs::create_dir_all(&sc).expect("make self-contained");
        for name in [FP16, "tokenizer.json", "decision_config.json"] {
            link(&root.join(name), &fp16_only.join(name));
        }
        for name in ["tokenizer.json", "decision_config.json"] {
            copy_small(&root.join(name), &sc.join(name));
        }
        if !sc.join(Q8).exists() {
            pack_q8_file_with(&fp16, &sc.join(Q8), &Path::new(DATA).join("q8/q8_smooth_stats.bin"), true).expect("pack v3");
        }
        let bad = root.join("bad-q8");
        let _ = fs::remove_dir_all(&bad);
        fs::create_dir_all(&bad).expect("make bad-q8");
        Folders { two_file: root, fp16_only, self_contained: sc, bad }
    })
}

fn pages() -> Vec<Page> {
    let pages: Vec<Page> = serde_json::from_slice(&fs::read(Path::new(DATA).join("facts_blob_regression_pages.json")).expect("pages")).expect("parse pages");
    assert_eq!(pages.len(), 12, "twelve recorded verdict cases");
    pages
}

struct Rig {
    tok: GlideTokenizer,
    prompter: Prompter,
    cfg: DecisionConfig,
}

fn rig(dir: &Path) -> Rig {
    let cfg: DecisionConfig = serde_json::from_slice(&fs::read(dir.join("decision_config.json")).expect("config")).expect("parse config");
    let tok = GlideTokenizer::from_file(&dir.join("tokenizer.json"), Some(&cfg)).expect("tokenizer");
    Rig { tok, prompter: Prompter::from_config(&cfg).expect("prompter"), cfg }
}

impl Rig {
    fn prompt(&self, p: &Page) -> String {
        self.prompter.format_choice(&custom_rule_request(&p.text, &p.rule)).expect("prompt")
    }

    fn logits(&self, s: &MsiSession, p: &Page) -> Vec<f32> {
        let ids = self.tok.encode_single(&self.prompt(p)).expect("ids");
        let mask = vec![1i64; ids.len()];
        s.forward_batch_ids(&ids, &mask, 1, ids.len()).expect("forward").remove(0)
    }

    /// The class probabilities, `violates_rule` first.
    fn probs(&self, logits: &[f32]) -> Vec<f64> {
        softmax_slice(logits, 2, self.cfg.temperature).expect("softmax")
    }
}

fn verdict(p: &[f64]) -> &'static str {
    if p[0] >= DEFAULT_CUSTOM_RULE_THRESHOLD {
        "BLOCK"
    } else {
        "ALLOW"
    }
}

fn backends() -> Vec<(bool, &'static str)> {
    let mut v = vec![(false, "cpu")];
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        v.push((true, "metal"));
    }
    v
}

/// Opens `dir`'s weights on one backend and scores every page: the weights kind and the logits.
fn run_all(dir: &Path, metal: bool, pages: &[Page]) -> (&'static str, Vec<Vec<f32>>) {
    let (rig, s) = (rig(dir), MsiSession::open(&dir.join(FP16), metal).expect("open session"));
    (s.weights_kind(), pages.iter().map(|p| rig.logits(&s, p)).collect())
}

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

fn sha_hex(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn two_file_q8_matches_fp16_on_all_twelve_verdicts() {
    let (f, pages) = (folders(), pages());
    let r = rig(&f.two_file);
    for (metal, name) in backends() {
        let (fp_kind, fp) = run_all(&f.fp16_only, metal, &pages);
        let (q_kind, q) = run_all(&f.two_file, metal, &pages);
        assert_eq!((fp_kind, q_kind), ("fp16", "q8"), "{name}: the folders must run FP16 and q8");
        let mut worst = 0.0f64;
        for ((page, a), b) in pages.iter().zip(&fp).zip(&q) {
            let (pa, pb) = (r.probs(a), r.probs(b));
            assert_eq!(verdict(&pa), verdict(&pb), "{name} {}: q8 and FP16 verdicts differ", page.domain);
            assert_eq!(verdict(&pb), page.expected, "{name} {}: wrong verdict", page.domain);
            worst = pa.iter().zip(&pb).map(|(x, y)| (x - y).abs()).fold(worst, f64::max);
        }
        println!("{name}: largest probability difference q8 vs FP16 = {worst:.5}");
        assert!(worst <= TOLERANCE, "{name}: probability difference {worst} is over {TOLERANCE}");
    }
    println!("two file q8 matches fp16 on all twelve verdicts");
}

#[test]
fn self_contained_q8_answers_with_no_fp16_file() {
    let (f, pages) = (folders(), pages());
    let has_fp16 = fs::read_dir(&f.self_contained).expect("list").flatten().any(|e| e.path().extension().is_some_and(|x| x == "glidem"));
    assert!(!has_fp16, "the self-contained folder must hold no FP16 .glidem");
    let q = Q8Weights::open(&f.self_contained.join(Q8)).expect("open v3");
    assert!(q.ext().is_some(), "the file must be version 3");
    // The stored tensors are the FP16 ones, bit for bit.
    let fp16 = select(&f.fp16_only.join(FP16), false).expect("FP16").weights;
    let own = select(&f.self_contained.join(FP16), true).expect("v3").weights;
    let mut kinds = vec![(-1, TensorKind::TokEmb), (-1, TensorKind::EmbNorm), (-1, TensorKind::FinalNorm), (-1, TensorKind::Readout)];
    kinds.extend(fp16.tensor(0, TensorKind::AttnNorm).ok().map(|_| (0, TensorKind::AttnNorm)));
    for (layer, kind) in kinds {
        let (a, b) = (fp16.tensor(layer, kind).expect("FP16 tensor"), own.tensor(layer, kind).expect("stored tensor"));
        assert!(a.1.iter().zip(b.1).all(|(x, y)| x.to_bits() == y.to_bits()) && a.1.len() == b.1.len(), "{kind:?} differs");
    }
    let r = rig(&f.self_contained);
    for (metal, name) in backends() {
        let (kind, logits) = run_all(&f.self_contained, metal, &pages);
        assert_eq!(kind, "q8", "{name}: must run q8 from the one file");
        for (page, l) in pages.iter().zip(&logits) {
            assert!(l.iter().all(|x| x.is_finite()), "{name} {}: logits are not finite", page.domain);
            assert_eq!(verdict(&r.probs(l)), page.expected, "{name} {}: wrong verdict", page.domain);
        }
    }
    println!("a self contained q8 file answers on metal and cpu with no fp16 file in the folder");
}

#[test]
fn self_contained_and_two_file_q8_give_the_same_bits() {
    let (f, pages) = (folders(), pages());
    for (metal, name) in backends() {
        let (_, two) = run_all(&f.two_file, metal, &pages);
        let (kind, one) = run_all(&f.self_contained, metal, &pages);
        assert_eq!(kind, "q8");
        for ((page, a), b) in pages.iter().zip(&two).zip(&one) {
            assert_eq!(bits(a), bits(b), "{name} {}: logits differ", page.domain);
        }
    }
    println!("self contained and two file q8 give the same bits on metal and cpu");
}

/// A folder `name` under bad-q8 with the FP16 file linked in (when `with_fp16`) and `q8` as the q8 file.
fn case(name: &str, with_fp16: bool, q8: &[u8]) -> PathBuf {
    let f = folders();
    let dir = f.bad.join(name);
    fs::create_dir_all(&dir).expect("case folder");
    if with_fp16 {
        link(&f.two_file.join(FP16), &dir.join(FP16));
    }
    for t in ["tokenizer.json", "decision_config.json"] {
        link(&f.two_file.join(t), &dir.join(t));
    }
    fs::write(dir.join(Q8), q8).expect("write the bad q8 file");
    dir
}

fn prefix(path: &Path, n: usize) -> Vec<u8> {
    let mut b = fs::read(path).expect("read");
    b.truncate(n);
    b
}

#[test]
fn a_bad_q8_file_is_reported_and_the_loader_falls_back() {
    let (f, pages) = (folders(), pages());
    let (v2, v3) = (f.two_file.join(Q8), f.self_contained.join(Q8));
    let mut unknown = prefix(&v3, 65536);
    unknown[8..12].copy_from_slice(&9u32.to_le_bytes());
    let bad = [("cut-v2", prefix(&v2, 65536)), ("cut-v3", prefix(&v3, 1 << 20)), ("unknown-version", unknown), ("garbage", vec![7u8; 1000])];
    for (name, bytes) in bad {
        let dir = case(name, true, &bytes);
        let chosen = select(&dir.join(FP16), true).unwrap_or_else(|e| panic!("{name}: must fall back to FP16: {e}"));
        let note = chosen.note.expect("the bad file is named in a log line");
        assert!(chosen.q8.is_none() && note.contains(&dir.join(Q8).display().to_string()) && note.contains("ignoring"), "{name}: {note}");
        assert_eq!(fs::read(dir.join(Q8)).expect("read back"), bytes, "{name}: the bad file was written to");
        let alone = case(&format!("{name}-alone"), false, &bytes);
        let err = select(&alone.join(FP16), true).err().unwrap_or_else(|| panic!("{name}: no FP16 and no good q8 must be an error")).to_string();
        assert!(err.contains("no usable weights") && err.contains("ignoring"), "{name}: {err}");
        assert_eq!(fs::read(alone.join(Q8)).expect("read back"), bytes);
        let s = MsiSession::open(&dir.join(FP16), false).expect("open falls back");
        assert_eq!(s.weights_kind(), "fp16", "{name}");
        assert!(rig(&dir).logits(&s, &pages[0]).iter().all(|x| x.is_finite()));
    }
    // A v2 file with no FP16 file next to it is a plain error; the order is v3, v2 + FP16, FP16.
    let lone = f.bad.join("v2-alone");
    fs::create_dir_all(&lone).expect("folder");
    link(&v2, &lone.join(Q8));
    assert!(select(&lone.join(FP16), true).is_err_and(|e| e.to_string().contains("no usable weights")));
    let both = f.bad.join("v3-with-fp16");
    fs::create_dir_all(&both).expect("folder");
    link(&f.two_file.join(FP16), &both.join(FP16));
    link(&v3, &both.join(Q8));
    let first = select(&both.join(FP16), true).expect("v3 with FP16");
    let ext = first.q8.as_ref().and_then(Q8Weights::ext).expect("v3 is picked first");
    assert_eq!(first.weights.raw_bytes().len(), ext.len, "the weights come from the embedded image");
    let second = select(&f.two_file.join(FP16), true).expect("v2 with FP16");
    assert!(second.q8.is_some_and(|q| q.ext().is_none()) && second.weights.raw_bytes().len() > ext.len, "v2 uses its FP16 file");
    let third = select(&f.fp16_only.join(FP16), true).expect("FP16 alone");
    assert!(third.q8.is_none() && third.note.is_none());
    println!("a bad q8 file is reported and the loader falls back safely");
}

#[test]
fn the_facts_blob_reaches_the_q8_model_whole() {
    let f = folders();
    let pages = pages();
    let reference: Reference = serde_json::from_slice(&fs::read(Path::new(DATA).join("facts_blob_m4_cpu_reference.json")).expect("reference")).expect("parse reference");
    assert_eq!(reference.pages.len(), pages.len());
    for (page, r) in pages.iter().zip(&reference.pages) {
        assert_eq!((&page.domain, &page.rule), (&r.domain, &r.rule));
        assert_eq!(sha_hex(page.text.as_bytes()), r.text_sha256, "{}: the page text differs from the recorded one", page.domain);
    }
    let paths = [("fp16", &f.fp16_only), ("two-file q8", &f.two_file), ("self-contained q8", &f.self_contained)];
    let rigs: Vec<Rig> = paths.iter().map(|(_, d)| rig(d)).collect();
    for page in &pages {
        let base = (rigs[0].prompt(page), rigs[0].tok.encode_single(&rigs[0].prompt(page)).expect("ids").len());
        assert!(base.0.contains(&page.text), "{}: the prompt lost part of the Facts Blob", page.domain);
        assert!(base.1 <= rigs[0].cfg.max_len, "{}: {} tokens would be trimmed", page.domain, base.1);
        for ((name, _), r) in paths.iter().zip(&rigs) {
            let (prompt, n) = (r.prompt(page), r.tok.encode_single(&r.prompt(page)).expect("ids").len());
            assert_eq!((&prompt, n), (&base.0, base.1), "{} {}: prompt or token count differs from FP16", name, page.domain);
        }
    }
    for dir in [&f.two_file, &f.self_contained] {
        let s = MsiSession::open(&dir.join(FP16), false).expect("open");
        assert_eq!(s.weights_kind(), "q8");
        assert!(rigs[1].logits(&s, &pages[0]).iter().all(|x| x.is_finite()));
    }
    println!("the facts blob reaches the q8 model whole");
}
