//! The activation quantizer and the accumulation contract: exact rounding for every f32, zero
//! and non-finite blocks, the panel layout, and the portable tile against a naive loop.

use rayon::prelude::*;

use super::Rng;
use crate::msi::gemm_q8::layout::{code_of, BlockMatrixBuf, Q8Rows};
use crate::msi::gemm_q8::{gemm_q8_f32, quantize_rows, Q8Kernel, KBLOCK};

fn reference_code(v: f32) -> i8 {
    v.round().clamp(-127.0, 127.0) as i8
}

/// `code_of(v, 1.0)` equals `v.round().clamp(-127, 127)` for all 2^32 bit patterns, NaN included.
#[test]
#[cfg_attr(debug_assertions, ignore)]
fn rounding_identity_holds_for_every_f32() {
    let bad = (0..=u32::MAX).into_par_iter().find_any(|&bits| {
        let v = f32::from_bits(bits);
        code_of(v, 1.0) != reference_code(v)
    });
    assert!(bad.is_none(), "rounding differs at bits {:#010x}", bad.unwrap_or(0));
}

#[test]
fn scaled_rounding_matches_the_formula_on_random_blocks() {
    let mut rng = Rng::new(11);
    for _ in 0..2000 {
        let x: Vec<f32> = (0..64).map(|_| (rng.next() >> 40) as f32 / 1e4 - 800.0).collect();
        let (mut codes, mut wide, mut scales) = (vec![0i8; 64], vec![], vec![0f32; 1]);
        quantize_rows(&x, 1, 64, &mut codes, &mut wide, &mut scales);
        let amax = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert_eq!(scales[0], amax / 127.0);
        for (c, v) in codes.iter().zip(&x) {
            assert_eq!(*c, ((v * (127.0 / amax)).round().clamp(-127.0, 127.0)) as i8);
        }
    }
}

#[test]
fn zero_and_non_finite_blocks_give_zero_codes_and_scale() {
    let mut x = vec![0.0f32; 4 * 64];
    x[64] = f32::INFINITY;
    x[128 + 3] = f32::NAN;
    x[128 + 4] = 2.0;
    x[192 + 7] = f32::NEG_INFINITY;
    let (mut codes, mut wide, mut scales) = (vec![1i8; x.len()], vec![1i16; x.len()], vec![9f32; 4]);
    quantize_rows(&x, 4, 64, &mut codes, &mut wide, &mut scales);
    assert!(codes[..64].iter().all(|&c| c == 0) && scales[0] == 0.0, "zero block");
    assert!(codes[64..128].iter().all(|&c| c == 0) && scales[1] == 0.0, "inf block");
    assert_eq!((codes[128 + 3], codes[128 + 4], scales[2]), (0, 127, 2.0 / 127.0), "NaN element is code 0");
    assert!(codes[192..].iter().all(|&c| c == 0) && scales[3] == 0.0, "-inf block");
    assert!(wide.iter().zip(&codes).all(|(&w, &c)| w == c as i16), "wide copy equals the codes");
}

/// Panel bytes at `(kk / 4) * 64 + j * 4 + kk % 4`, scales and column sums at `[(p * nb + b) * 16 + j]`.
#[test]
fn panel_layout_places_codes_scales_and_column_sums() {
    let (n, k, nb) = (32, 128, 2);
    let mut rng = Rng::new(3);
    let codes: Vec<i8> = (0..n * k).map(|_| rng.code()).collect();
    let scales: Vec<f32> = (0..n * nb).map(|i| 1.0 + i as f32).collect();
    let buf = BlockMatrixBuf::from_codes(n, k, &codes, &scales);
    let m = buf.view();
    assert!(m.sizes_match());
    for r in 0..n {
        let (p, j) = (r / 16, r % 16);
        for kk in 0..k {
            assert_eq!(m.codes[p * 16 * k + (kk / 4) * 64 + j * 4 + kk % 4], codes[r * k + kk]);
        }
        for b in 0..nb {
            assert_eq!(m.scales[(p * nb + b) * 16 + j], scales[r * nb + b]);
            let sum: i32 = codes[r * k + b * KBLOCK..r * k + (b + 1) * KBLOCK].iter().map(|&c| c as i32).sum();
            assert_eq!(m.colsums[(p * nb + b) * 16 + j], sum);
        }
    }
}

/// The portable tile is the contract: acc = 0.0, then per block `fma(isum as f32, sa * sw, acc)`.
#[test]
fn portable_tile_equals_the_naive_contract_loop() {
    let (m, n, k) = (7, 32, 320);
    let nb = k / KBLOCK;
    let mut rng = Rng::new(21);
    let w_codes: Vec<i8> = (0..n * k).map(|_| rng.code()).collect();
    let w_scales: Vec<f32> = (0..n * nb).map(|_| rng.scale()).collect();
    let a_codes: Vec<i8> = (0..m * k).map(|_| rng.code()).collect();
    let a_scales: Vec<f32> = (0..m * nb).map(|_| rng.scale()).collect();
    let w = BlockMatrixBuf::from_codes(n, k, &w_codes, &w_scales);
    let rows = Q8Rows { m, k, codes: &a_codes, wide: &[], scales: &a_scales };
    let mut out = vec![f32::NAN; m * n];
    gemm_q8_f32(Q8Kernel::Portable, &rows, &w.view(), &mut out);
    for r in 0..m {
        for c in 0..n {
            let mut acc = 0.0f32;
            for b in 0..nb {
                let isum: i32 = (b * KBLOCK..(b + 1) * KBLOCK).map(|i| a_codes[r * k + i] as i32 * w_codes[c * k + i] as i32).sum();
                acc = (isum as f32).mul_add(a_scales[r * nb + b] * w_scales[c * nb + b], acc);
            }
            assert_eq!(out[r * n + c].to_bits(), acc.to_bits(), "({r},{c})");
        }
    }
}

/// `quantize_rows` (AVX2 on x86) must equal the scalar `quantize_block` per block, bit for bit,
/// with and without wide rows.
fn assert_rows_match_blocks(x: &[f32], m: usize, k: usize) {
    use crate::msi::gemm_q8::layout::quantize_block;
    let nb = k / 64;
    for with_wide in [false, true] {
        let (mut codes, mut scales) = (vec![0i8; m * k], vec![0f32; m * nb]);
        let mut wide = vec![0i16; if with_wide { m * k } else { 0 }];
        quantize_rows(x, m, k, &mut codes, &mut wide, &mut scales);
        for b in 0..m * nb {
            let mut want = [0i8; 64];
            let s = quantize_block(&x[b * 64..(b + 1) * 64], &mut want);
            assert_eq!(scales[b].to_bits(), s.to_bits(), "scale m={m} block {b}");
            assert_eq!(&codes[b * 64..(b + 1) * 64], &want, "codes m={m} block {b}");
            if with_wide {
                assert!(wide[b * 64..(b + 1) * 64].iter().zip(want).all(|(&w, c)| w == c as i16), "wide m={m} block {b}");
            }
        }
    }
}

/// Ordinary, tiny, huge, half-step, NaN-mixed and infinite blocks on the serial (m < 16) and
/// parallel (m >= 16) paths.
#[test]
fn quantize_rows_matches_the_scalar_block_quantizer() {
    let k = 192;
    for m in [1, 5, 15, 16, 37] {
        let mut rng = Rng::new(900 + m as u64);
        let mut x: Vec<f32> = (0..m * k)
            .map(|i| {
                let u = (rng.next() >> 40) as f32 / 8.4e6 - 1.0;
                match (i / 64) % 6 {
                    0 => u * 3.0,
                    1 => u * 1e-38,
                    2 => u * 3e30,
                    3 => (((rng.next() >> 40) % 255) as f32 - 127.0) * 0.5,
                    4 => if i % 7 == 0 { f32::NAN } else { u },
                    _ => if i % 64 == 5 { f32::INFINITY } else { u },
                }
            })
            .collect();
        x[0] = 0.0;
        assert_rows_match_blocks(&x, m, k);
    }
}

/// Edge blocks, one kind per block: all zero, all NaN, negative infinity, only negative zero,
/// every exact tie at inverse scale 1.0, and zeros inside a block so tiny that `127 / amax` is
/// infinite (`0 * inf` is NaN and must give code 0).
#[test]
fn quantize_rows_matches_the_scalar_quantizer_on_edge_blocks() {
    let k = 64 * 10;
    let row: Vec<f32> = (0..k)
        .map(|i| {
            let (b, j) = (i / 64, i % 64);
            let u = ((i * 37) % 101) as f32 / 50.0 - 1.0;
            match b {
                0 => 0.0,
                1 => f32::NAN,
                2 => if j == 9 { f32::NEG_INFINITY } else { u },
                3 => -0.0,
                // 127.0 makes the inverse scale exactly 1.0; the rest walk -126.5 ..= 126.5.
                4..=8 => if j == 0 { 127.0 } else { (((b - 4) * 63 + j - 1) % 254) as f32 - 126.5 },
                _ => if j % 3 == 0 { 0.0 } else { u * 1e-38 },
            }
        })
        .collect();
    for m in [1, 16, 21] {
        let x: Vec<f32> = row.iter().copied().cycle().take(m * k).collect();
        assert_rows_match_blocks(&x, m, k);
        let (mut codes, mut scales) = (vec![1i8; m * k], vec![1f32; m * 10]);
        quantize_rows(&x, m, k, &mut codes, &mut [], &mut scales);
        let (c, s) = (&codes[(m - 1) * k..], &scales[(m - 1) * 10..]);
        assert!(s[..4].iter().all(|v| v.to_bits() == 0) && c[..256].iter().all(|&v| v == 0), "zeroed blocks m={m}");
        assert_eq!(s[4].to_bits(), 1f32.to_bits(), "tie scale m={m}");
        // Ties round away from zero: -126.5 -> -127, -0.5 -> -1, 0.5 -> 1, 126.5 -> 127.
        assert_eq!((c[4 * 64 + 1], c[6 * 64 + 1], c[6 * 64 + 2], c[8 * 64 + 2]), (-127, -1, 1, 127), "ties m={m}");
        assert!(s[9] > 0.0 && (0..64).step_by(3).all(|j| c[9 * 64 + j] == 0), "tiny block zeros m={m}");
    }
}
