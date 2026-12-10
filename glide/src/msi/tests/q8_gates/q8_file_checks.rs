//! Bad q8 files and bad statistics files are errors, never panics. The images are tiny synthetic
//! v2 files (one layer, hidden 64, inter 64) built by the packer's own encoder.

use crate::msi::packed_weights::TensorKind;
use crate::msi::q8_cpu::q8_pack::encode_for_test;
use crate::msi::q8_cpu::q8_weights::{parse, Dims, Header, Q8Weights};
use crate::msi::q8_cpu::SmoothStats;

const D: Dims = Dims { layers: 1, hidden: 64, inter: 64 };
const TOC: usize = 256;

fn header() -> Header {
    let mut fp16_header = [0u8; 72];
    for (off, v) in [(8, 1u32), (12, 64), (20, 64)] {
        fp16_header[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    Header { fp16_header, fp16_sha: [1; 32], alpha: 0.65, stats_sha: [2; 32], small_sha: [3; 32], tensor_sha: [4; 32] }
}

fn image() -> Vec<u8> {
    encode_for_test(&D, &header()).expect("synthetic image")
}

fn put32(b: &mut [u8], off: usize, v: u32) {
    b[off..off + 4].copy_from_slice(&v.to_le_bytes());
}

fn put64(b: &mut [u8], off: usize, v: u64) {
    b[off..off + 8].copy_from_slice(&v.to_le_bytes());
}

#[test]
fn a_good_image_parses_and_maps() {
    let img = image();
    let (h, d, toc, _) = parse(&img).expect("good image");
    assert_eq!((h.alpha, d, toc.len()), (0.65, D, 5));
    let path = std::env::temp_dir().join(format!("q8-file-checks-{}.glidem-q8", std::process::id()));
    std::fs::write(&path, &img).expect("write");
    let q = Q8Weights::open(&path).expect("open");
    let _ = std::fs::remove_file(&path);
    assert_eq!(q.matrix(0, TensorKind::Wqkv).map(|m| (m.n, m.k)).ok(), Some((192, 64)));
    assert_eq!(q.norm_f32(0, TensorKind::MlpNorm).map(<[f32]>::len).ok(), Some(64));
    assert!(q.norm_f32(0, TensorKind::AttnNorm).is_err(), "layer 0 has no stored attention norm");
}

#[test]
fn every_corruption_is_an_error() {
    let good = image();
    let cases: Vec<(&str, Box<dyn Fn(&mut Vec<u8>)>)> = vec![
        ("empty", Box::new(|b| b.clear())),
        ("255 bytes", Box::new(|b| b.truncate(255))),
        ("one byte short", Box::new(|b| b.truncate(b.len() - 1))),
        ("bad magic", Box::new(|b| b[0] ^= 0xFF)),
        ("bad version", Box::new(|b| put32(b, 8, 1))),
        ("bad nr", Box::new(|b| put32(b, 12, 8))),
        ("bad kblock", Box::new(|b| put32(b, 144, 32))),
        ("total differs", Box::new(|b| put64(b, 32, 12345))),
        ("count differs", Box::new(|b| put32(b, 20, 4))),
        ("payload offset not aligned", Box::new(|b| put64(b, 24, 16385))),
        ("table out of bounds", Box::new(|b| put64(b, TOC + 4 * 32 + 24, 1 << 40))),
        ("overlap", Box::new(|b| put64(b, TOC + 32 + 24, 0))),
        ("misaligned offset", Box::new(|b| put64(b, TOC + 2 * 32 + 24, 1))),
        ("dtype mismatch", Box::new(|b| put32(b, TOC + 16, 4))),
        ("v1 dtype", Box::new(|b| put32(b, TOC + 16, 1))),
        ("duplicate entry", Box::new(|b| b.copy_within(TOC..TOC + 32, TOC + 32))),
        ("rows not a multiple of 16", Box::new(|b| put32(b, TOC + 8, 190))),
        ("cols not a multiple of 64", Box::new(|b| put32(b, TOC + 12, 60))),
        ("reserved not zero", Box::new(|b| put32(b, TOC + 2 * 32 + 20, 1))),
        ("unknown kind", Box::new(|b| put32(b, TOC + 4, 999))),
        ("bad smoothing mask", Box::new(|b| put32(b, 152, 0b11))),
        ("alpha is NaN", Box::new(|b| b[148..152].copy_from_slice(&f32::NAN.to_le_bytes()))),
        ("implausible layers", Box::new(|b| put32(b, 40 + 8, 0))),
    ];
    for (what, corrupt) in &cases {
        let mut img = good.clone();
        corrupt(&mut img);
        assert!(parse(&img).is_err(), "{what} was accepted");
    }
}

#[test]
fn a_v1_file_says_to_run_pack_q8() {
    let mut img = image();
    img[..8].copy_from_slice(b"GLIDEQ81");
    let msg = parse(&img).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(msg.contains("pack-q8"), "message was: {msg}");
}

fn stats() -> SmoothStats {
    let n = SmoothStats::per_layer(&D);
    SmoothStats { alpha: 0.65, fp16_tensor_sha: [7; 32], calib_sha: [8; 32], x_max: vec![1.5; n], s: vec![1.0; n] }
}

#[test]
fn stats_file_round_trips_and_rejects_corruption() {
    let (good, sha) = (stats(), [7u8; 32]);
    let bytes = good.encode(&D);
    assert_eq!(bytes.len(), SmoothStats::file_bytes(&D));
    assert_eq!(SmoothStats::decode(&bytes, &D, &sha).ok(), Some(good.clone()));

    let mut bad_s = good.clone();
    bad_s.s[100] = 5000.0;
    let mut layer0 = good.clone();
    layer0.s[3] = 2.0;
    let mut nan_x = good.clone();
    nan_x.x_max[5] = f32::NAN;
    let mut nan_alpha = good.clone();
    nan_alpha.alpha = f32::NAN;
    let encoded = |s: &SmoothStats| s.encode(&D);
    let flip = |off: usize| {
        let mut b = bytes.clone();
        b[off] ^= 1;
        b
    };
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", vec![]),
        ("truncated", bytes[..bytes.len() - 1].to_vec()),
        ("bad magic", flip(0)),
        ("bad version", flip(8)),
        ("other layers", flip(12)),
        ("other hidden", flip(16)),
        ("bad sections", flip(28)),
        ("other model", flip(32)),
        ("payload hash", flip(bytes.len() - 1)),
        ("s out of range", encoded(&bad_s)),
        ("layer 0 factor not 1", encoded(&layer0)),
        ("NaN maximum", encoded(&nan_x)),
        ("NaN alpha", encoded(&nan_alpha)),
    ];
    for (what, b) in &cases {
        assert!(SmoothStats::decode(b, &D, &sha).is_err(), "{what} was accepted");
    }
    assert!(SmoothStats::decode(&bytes, &D, &[9u8; 32]).is_err(), "other FP16 tensors were accepted");
}
