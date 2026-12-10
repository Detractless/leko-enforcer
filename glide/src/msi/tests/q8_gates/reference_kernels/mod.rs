//! Reference lanes for the speed probe only, so one job times the shipped kernel side by side
//! with them: the lab base (the shipped tile with the scalar quantizer it had at 0b9e88c) and
//! the frozen 6-row tile of lab branch d. The lane list is empty off x86_64 or without AVX2.
//! `vnni_lanes` is the second list: the shipped VNNI tiles and their candidates.

mod row_quantizers;
#[cfg(target_arch = "x86_64")]
mod six_row_tile;
mod tile_driver;
#[cfg(target_arch = "x86_64")]
mod vnni_half_tiles;
#[cfg(target_arch = "x86_64")]
mod vnni_lanes;
#[cfg(target_arch = "x86_64")]
mod vnni_wide_tiles;

pub use row_quantizers::quantize;
#[cfg(target_arch = "x86_64")]
pub use vnni_lanes::vnni_lanes;
pub use tile_driver::{gemm_through, Lane};

#[cfg(target_arch = "x86_64")]
pub fn lanes() -> Vec<Lane> {
    use crate::msi::gemm_q8::kernel_choice::{entry_for, is_runnable, Q8Kernel};
    use row_quantizers::Quant;
    let Some(shipped) = entry_for(Q8Kernel::Avx2).filter(|e| is_runnable(e)) else {
        return vec![];
    };
    let tile = shipped.tile.expect("runnable");
    vec![
        // The lab base: the shipped tile and driver knobs, activations from the scalar quantizer.
        Lane { name: "base", tile, mr: shipped.mr, mc: 72, chunk_codes: 256 << 10, widen: None, quant: Quant::Scalar },
        // Lab branch d with its driver knobs and the shipped quantizer.
        Lane {
            name: "d6x16",
            tile: six_row_tile::tile,
            mr: six_row_tile::MR,
            mc: 132,
            chunk_codes: 32 << 10,
            widen: Some(six_row_tile::widen_panels),
            quant: Quant::Shipped,
        },
    ]
}

#[cfg(not(target_arch = "x86_64"))]
pub fn lanes() -> Vec<Lane> {
    vec![]
}

#[cfg(not(target_arch = "x86_64"))]
pub fn vnni_lanes() -> Vec<Lane> {
    vec![]
}

/// Every lane returns the portable bits, on 1 and 4 threads, with full and ragged tiles.
#[test]
fn every_reference_lane_equals_portable() {
    use super::Rng;
    use crate::msi::gemm_q8::layout::{BlockMatrixBuf, Q8Rows};
    use crate::msi::gemm_q8::{gemm_q8_f32, quantize_rows, Q8Kernel, KBLOCK};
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
            let (mut lc, mut lw, mut ls) = (vec![1i8; m * k], vec![1i16; m * k], vec![1f32; m * nb]);
            quantize(lane.quant, &x, m, k, &mut lc, &mut lw, &mut ls);
            assert!(lc == ac && ls.iter().zip(&asc).all(|(a, b)| a.to_bits() == b.to_bits()), "{} quantizer m={m}", lane.name);
            for threads in [1, 4] {
                let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
                let mut got = vec![f32::NAN; m * n];
                pool.install(|| gemm_through(&lane, &Q8Rows { m, k, codes: &lc, wide: &lw, scales: &ls }, &w.view(), &mut got));
                let bad = want.iter().zip(&got).position(|(a, b)| a.to_bits() != b.to_bits());
                assert!(bad.is_none(), "lane {} m={m} threads={threads} differs at {bad:?}", lane.name);
            }
        }
        println!("Q8_LANES_TESTED m={m} lanes={}", lanes().len());
    }
}
