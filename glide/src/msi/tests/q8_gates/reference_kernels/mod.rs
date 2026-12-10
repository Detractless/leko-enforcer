//! Frozen copies of earlier plain AVX2 tiles and quantizers plus a driver with open knobs, kept
//! for the speed probe only: one job times the shipped kernel side by side with them. The lane
//! list is empty off x86_64 or without AVX2.

#[cfg(target_arch = "x86_64")]
mod base_tile;
mod row_quantizers;
#[cfg(target_arch = "x86_64")]
mod six_row_tile;
mod tile_driver;

pub use row_quantizers::quantize;
pub use tile_driver::{gemm_through, skewed, Lane, SKEW_ROOM};

#[cfg(target_arch = "x86_64")]
pub fn lanes() -> Vec<Lane> {
    use crate::msi::gemm_q8::kernel_choice::{entry_for, is_runnable, Q8Kernel};
    use row_quantizers::Quant;
    let Some(shipped) = entry_for(Q8Kernel::Avx2).filter(|e| is_runnable(e)) else {
        return vec![];
    };
    let (tile, widen) = (shipped.tile.expect("runnable"), shipped.widen);
    let base = Lane { name: "base", tile: base_tile::tile, mr: base_tile::MR, mc: 72, chunk_codes: 256 << 10, widen: None, quant: Quant::PlainScalar, skew: None };
    // Lab branch d with its driver knobs and the AVX2 quantizer.
    let six = Lane { name: "d6x16_a", tile: six_row_tile::tile, mr: six_row_tile::MR, mc: 132, chunk_codes: 32 << 10, widen: Some(six_row_tile::widen_panels), quant: Quant::PlainAvx2, skew: Some(0) };
    // The shipped tile through this driver with the shipped knobs.
    let ship = Lane { name: "avx2_a", tile, mr: 16, mc: 72, chunk_codes: 128 << 10, widen, quant: Quant::Shipped, skew: Some(0) };
    vec![
        base,
        // Candidate 1: the base tile with the AVX2 quantizer.
        Lane { name: "base_fastq", quant: Quant::PlainAvx2, ..base },
        // Each wide tile with its 32-byte loads cache-line aligned (`_a`) and split (`_m`).
        six,
        Lane { name: "d6x16_m", skew: Some(8), ..six },
        ship,
        Lane { name: "avx2_m", skew: Some(8), ..ship },
    ]
}

#[cfg(not(target_arch = "x86_64"))]
pub fn lanes() -> Vec<Lane> {
    vec![]
}

/// Every lane returns the portable bits, on 1 and 4 threads, with full and ragged tiles.
#[test]
fn every_reference_lane_equals_portable() {
    use super::Rng;
    use crate::msi::gemm_q8::layout::{BlockMatrixBuf, Q8Rows};
    use crate::msi::gemm_q8::{gemm_q8_f32, quantize_rows, wide_len, Q8Kernel, KBLOCK};
    let (n, k) = (48, 192);
    let nb = k / KBLOCK;
    for m in [1usize, 7, 20, 37, 150] {
        let mut rng = Rng::new(40 + m as u64);
        let x: Vec<f32> = (0..m * k).map(|_| ((rng.next() >> 40) as f32 / 8.4e6 - 1.0) * 3.0).collect();
        let codes: Vec<i8> = (0..n * k).map(|_| rng.code()).collect();
        let scales: Vec<f32> = (0..n * nb).map(|_| rng.scale()).collect();
        let w = BlockMatrixBuf::from_codes(n, k, &codes, &scales);
        let (mut ac, mut asc, mut want) = (vec![0i8; m * k], vec![0f32; m * nb], vec![f32::NAN; m * n]);
        quantize_rows(&x, m, k, &mut ac, &mut [], &mut asc);
        gemm_q8_f32(Q8Kernel::Portable, &Q8Rows { m, k, codes: &ac, wide: &[], scales: &asc }, &w.view(), &mut want);
        for lane in lanes() {
            let (mut lc, mut lw, mut ls) = (vec![1i8; m * k], vec![1i16; wide_len(m, k) + SKEW_ROOM], vec![1f32; m * nb]);
            let lw = skewed(&mut lw, wide_len(m, k), lane.skew);
            quantize(lane.quant, &x, m, k, &mut lc, lw, &mut ls);
            assert!(lc == ac && ls.iter().zip(&asc).all(|(a, b)| a.to_bits() == b.to_bits()), "{} quantizer m={m}", lane.name);
            for threads in [1, 4] {
                let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
                let mut got = vec![f32::NAN; m * n];
                pool.install(|| gemm_through(&lane, &Q8Rows { m, k, codes: &lc, wide: lw, scales: &ls }, &w.view(), &mut got));
                let bad = want.iter().zip(&got).position(|(a, b)| a.to_bits() != b.to_bits());
                assert!(bad.is_none(), "lane {} m={m} threads={threads} differs at {bad:?}", lane.name);
            }
        }
        println!("Q8_LANES_TESTED m={m} lanes={}", lanes().len());
    }
}
