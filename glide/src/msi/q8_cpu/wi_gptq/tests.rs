use super::solver::{hinv_chol, pack_quantized, quantize_gptq};
use super::{tri_len, WiGrams, WI_GRAM_HEADER_BYTES, WI_GRAM_MAGIC, WI_K, WI_LAYERS};
use crate::msi::gemm_q8::layout::{q8b_sections, KBLOCK, NR};

fn identity(k: usize) -> Vec<f32> {
    let mut m = vec![0.0f32; k * k];
    for i in 0..k {
        m[i * k + i] = 1.0;
    }
    m
}

#[test]
fn wi_gptq_tail_clamping_non_multiple_b() {
    // K=192 is a multiple of KBLOCK (64) but NOT a multiple of B (128).
    let (n, k, b) = (16usize, 192usize, 128usize);
    let w: Vec<f32> = (0..n * k).map(|i| ((i as f32 * 0.13).sin()) * 0.5).collect();
    let gram = identity(k);
    let u = hinv_chol(&gram, k, 0.01).expect("hinv succeeds");
    let (codes, scales) = quantize_gptq(&w, n, k, &u, b);
    assert_eq!(codes.len(), n * k);
    assert_eq!(scales.len(), n * (k / KBLOCK));
    assert!(scales.iter().all(|v| v.is_finite() && *v > 0.0));
}

#[test]
fn wi_gptq_zero_diagonal_gram_no_nan_inf() {
    // Mix of zero diagonal and rank-deficient rows/columns.
    let (n, k) = (16usize, 64usize);
    let mut gram = vec![0.0f32; k * k];
    for r in 0..k {
        for c in 0..k {
            if r < 8 && c < 8 {
                gram[r * k + c] = 1.0; // rank-1 block
            }
        }
    }
    let u = hinv_chol(&gram, k, 0.01).expect("damping fallback succeeds");
    assert!(u.iter().all(|v| v.is_finite()), "no NaN/Inf in U");
    let w: Vec<f32> = (0..n * k).map(|i| ((i as f32 * 0.27).cos()) * 0.25).collect();
    let (codes, scales) = quantize_gptq(&w, n, k, &u, 128);
    assert!(scales.iter().all(|v| v.is_finite() && *v >= 0.0));
    let sec = q8b_sections(n, k).unwrap();
    let mut out = vec![0u8; sec.total];
    pack_quantized(&codes, &scales, n, k, &mut out).unwrap();
    assert_eq!(out.len(), sec.total);
}

#[test]
fn wi_gptq_rejects_invalid_gram_header_and_dims() {
    let valid = WiGrams {
        layers: 1,
        k: WI_K,
        rows: vec![16],
        upper: vec![vec![0.0; tri_len(WI_K)]],
    };
    let enc = valid.encode();
    assert!(WiGrams::decode(&enc, 1, WI_K).is_ok());

    // Bad magic
    let mut bad_magic = enc.clone();
    bad_magic[0..8].copy_from_slice(b"BADMAGIC");
    assert!(WiGrams::decode(&bad_magic, 1, WI_K).is_err());

    // Wrong layer count
    assert!(WiGrams::decode(&enc, WI_LAYERS, WI_K).is_err());

    // K != 1024
    let mut wrong_k = enc.clone();
    wrong_k[0..8].copy_from_slice(WI_GRAM_MAGIC);
    wrong_k[12..16].copy_from_slice(&512u32.to_le_bytes());
    assert!(WiGrams::decode(&wrong_k, 1, WI_K).is_err());

    // Truncated payload
    assert!(WiGrams::decode(&enc[..WI_GRAM_HEADER_BYTES + 4], 1, WI_K).is_err());
}

#[test]
fn wi_gptq_packed_colsums_match_codes() {
    let (n, k) = (32usize, 128usize);
    let w: Vec<f32> = (0..n * k).map(|i| ((i as f32 * 0.09).sin()) * 0.8).collect();
    let u = hinv_chol(&identity(k), k, 0.01).unwrap();
    let (codes, scales) = quantize_gptq(&w, n, k, &u, 128);
    let sec = q8b_sections(n, k).unwrap();
    let mut out = vec![0u8; sec.total];
    pack_quantized(&codes, &scales, n, k, &mut out).unwrap();

    let nb = k / KBLOCK;
    let col_bytes = &out[sec.colsums.start..sec.colsums.start + n * nb * 4];
    for p in 0..(n / NR) {
        for b in 0..nb {
            for j in 0..NR {
                let r = p * NR + j;
                let expected: i32 = (0..KBLOCK).map(|c| i32::from(codes[r * k + b * KBLOCK + c])).sum();
                let off = (p * NR * nb + b * NR + j) * 4;
                let got = i32::from_le_bytes(col_bytes[off..off + 4].try_into().unwrap());
                assert_eq!(got, expected, "colsum mismatch at row={r} block={b}");
            }
        }
    }
}

#[test]
fn wi_gptq_correlated_nondiagonal_gram_tail_clamping_and_colsums() {
    // Non-multiple B tail (K=192, B=128) with strongly coupled PD Gram H = A^T A.
    let (n, k, b) = (16usize, 192usize, 128usize);
    let mut a = vec![0.0f32; k * k];
    for r in 0..k {
        for c in 0..k {
            let diag = if r == c { 1.5 } else { 0.0 };
            let coupling = if r.abs_diff(c) <= 8 { 0.65 / (1.0 + r.abs_diff(c) as f32) } else { 0.0 };
            a[r * k + c] = diag + coupling + ((r * 31 + c * 17) as f32 * 0.013).sin() * 0.1;
        }
    }
    let mut gram = vec![0.0f32; k * k];
    for i in 0..k {
        for j in 0..k {
            let mut s = 0.0f32;
            for p in 0..k {
                s += a[p * k + i] * a[p * k + j];
            }
            gram[i * k + j] = s;
        }
    }
    let w: Vec<f32> = (0..n * k).map(|i| ((i as f32 * 0.17).sin()) * 0.7).collect();
    let u = hinv_chol(&gram, k, 0.01).expect("hinv succeeds on correlated PD Gram");
    let (codes, scales) = quantize_gptq(&w, n, k, &u, b);

    // Compare against plain RTN (no off-diagonal propagation).
    let nb = k / KBLOCK;
    let mut rtn_codes = vec![0i8; n * k];
    for r in 0..n {
        for grp in 0..nb {
            let j = grp * KBLOCK;
            let m = w[r * k + j..r * k + j + KBLOCK].iter().fold(0.0f32, |acc, &v| acc.max(v.abs()));
            let s = m / 127.0;
            for c in 0..KBLOCK {
                rtn_codes[r * k + j + c] = if s == 0.0 { 0 } else { (w[r * k + j + c] / s).round().clamp(-127.0, 127.0) as i8 };
            }
        }
    }
    assert_ne!(codes, rtn_codes, "correlated Gram GPTQ must differ from plain RTN");
    assert!(scales.iter().all(|v| v.is_finite() && *v > 0.0));

    // Verify packed colsums match raw summed codes across every panel, block, and row.
    let sec = q8b_sections(n, k).unwrap();
    let mut out = vec![0u8; sec.total];
    pack_quantized(&codes, &scales, n, k, &mut out).unwrap();
    let col_bytes = &out[sec.colsums.start..sec.colsums.start + n * nb * 4];
    for p in 0..(n / NR) {
        for blk in 0..nb {
            for j in 0..NR {
                let r = p * NR + j;
                let expected: i32 = (0..KBLOCK).map(|c| i32::from(codes[r * k + blk * KBLOCK + c])).sum();
                let off = (p * NR * nb + blk * NR + j) * 4;
                let got = i32::from_le_bytes(col_bytes[off..off + 4].try_into().unwrap());
                assert_eq!(got, expected, "colsum mismatch at row={r} block={blk}");
            }
        }
    }
}

#[test]
fn rtn_default_path_untouched() {
    // Sanity check that our packer preserves exact block count and header bytes for default RTN.
    use crate::msi::q8_cpu::q8_pack::encode_for_test;
    use crate::msi::q8_cpu::q8_weights::{Dims, Header, VERSION};
    let d = Dims { layers: 1, hidden: 64, inter: 64 };
    let h = Header {
        fp16_header: [0; 72],
        fp16_sha: [1; 32],
        alpha: 0.5,
        stats_sha: [2; 32],
        small_sha: [3; 32],
        tensor_sha: [4; 32],
    };
    let img = encode_for_test(&d, &h).unwrap();
    assert_eq!(&img[0..8], b"GLIDEQ82");
    assert_eq!(u32::from_le_bytes(img[8..12].try_into().unwrap()), VERSION);
}
