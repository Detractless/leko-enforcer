//! The VNNI probe lanes: the 512-bit and 256-bit VNNI tiles shipped before (`_base`), the
//! product tiles (`_prod`) and the candidates of `vnni_wide_tiles` and `vnni_half_tiles`, and the
//! test that holds every one of them to the portable bits on the CPU it runs on. Lane names:
//! `z_` 512-bit, `y_` 256-bit AVX-VNNI, `e_` the same 256-bit tiles under AVX-512 VL (stand-in
//! on servers without AVX-VNNI).

use super::row_quantizers::Quant;
use super::tile_driver::Lane;
use super::{vnni_half_tiles as half, vnni_wide_tiles as wide};
use crate::msi::gemm_q8::kernel_choice::{entry_for, is_runnable, Q8Kernel};
use crate::msi::gemm_q8::TileFn;

fn lane(name: &'static str, tile: TileFn, mr: usize, quant: Quant) -> Lane {
    Lane { name, tile, mr, mc: 72, chunk_codes: 256 << 10, widen: None, quant }
}

/// Empty when the CPU has neither AVX-512 VNNI nor AVX-VNNI.
pub fn vnni_lanes() -> Vec<Lane> {
    let mut lanes = vec![];
    if wide::detected() {
        lanes.push(lane("z_base", wide::flip_in_loop::<12>, 12, Quant::Shipped));
        if let Some(e) = entry_for(Q8Kernel::Avx512Vnni).filter(|e| is_runnable(e)) {
            // The product tile through the probe driver: the gap to `avx512_vnni` is the noise.
            lanes.push(lane("z_prod", e.tile.expect("runnable"), e.mr, Quant::Shipped));
        }
        lanes.extend([
            lane("z_v1", wide::preflipped::<12, true>, 12, Quant::Flipped),
            lane("z_v2", wide::preflipped::<12, false>, 12, Quant::Flipped),
            lane("z_v2m14", wide::preflipped::<14, false>, 14, Quant::Flipped),
            lane("z_v2m16", wide::preflipped::<16, false>, 16, Quant::Flipped),
            lane("z_v2s", wide::scratch_flipped::<12>, 12, Quant::Shipped),
            lane("z_v2s16", wide::scratch_flipped::<16>, 16, Quant::Shipped),
            lane("z_v3p", wide::weights_flipped::<12>, 12, Quant::RowSums),
            lane("z_v3p16", wide::weights_flipped::<16>, 16, Quant::RowSums),
            lane("z_v3s", wide::scratch_weights_flipped::<12>, 12, Quant::Shipped),
            lane("e_base", half::evex::shipped_halves, half::MR, Quant::Shipped),
            lane("e_pair", half::evex::paired_halves, half::MR, Quant::Shipped),
            lane("e_pair_s", half::evex::scratch_paired_halves, half::MR, Quant::Shipped),
        ]);
    }
    if half::detected_vex() {
        if let Some(e) = entry_for(Q8Kernel::AvxVnni).filter(|e| is_runnable(e)) {
            lanes.push(lane("y_prod", e.tile.expect("runnable"), e.mr, Quant::Shipped));
        }
        lanes.extend([
            lane("y_base", half::vex::shipped_halves, half::MR, Quant::Shipped),
            lane("y_pair", half::vex::paired_halves, half::MR, Quant::Shipped),
            lane("y_pair_s", half::vex::scratch_paired_halves, half::MR, Quant::Shipped),
        ]);
    }
    lanes
}

/// Every VNNI lane returns the portable bits: extreme and random codes, K with one to five
/// scratch segments of 16 blocks (the last ones short) and past the 64 blocks of the product
/// tiles, full and ragged tiles, 1 and 4 threads.
#[test]
fn every_vnni_lane_equals_portable() {
    use super::super::Rng;
    use super::row_quantizers::finish;
    use super::tile_driver::gemm_through;
    use crate::msi::gemm_q8::layout::{BlockMatrixBuf, Q8Rows};
    use crate::msi::gemm_q8::{gemm_q8_f32, KBLOCK};
    let lanes = vnni_lanes();
    let pools: Vec<_> = [1, 4].iter().map(|&t| rayon::ThreadPoolBuilder::new().num_threads(t).build().unwrap()).collect();
    let mut cases = 0;
    // (activation code, weight code); 0 means random codes in -127..=127.
    for (fill_a, fill_w) in [(0i8, 0i8), (127, 127), (127, -127), (-127, 127), (-127, -127), (0, 127), (-127, 0)] {
        for (n, k) in [(16usize, 64usize), (48, 192), (32, 1088), (16, 2624), (16, 4160)] {
            let nb = k / KBLOCK;
            for m in [1usize, 5, 6, 7, 11, 12, 13, 14, 15, 16, 17, 29, 73, 85] {
                let mut rng = Rng::new((n * 7 + k + m) as u64 + fill_a as u8 as u64 * 3 + fill_w as u8 as u64 * 5);
                let mut code = |fill: i8| if fill == 0 { rng.code() } else { fill };
                let ac: Vec<i8> = (0..m * k).map(|_| code(fill_a)).collect();
                let wc: Vec<i8> = (0..n * k).map(|_| code(fill_w)).collect();
                let asc: Vec<f32> = (0..m * nb).map(|_| rng.scale()).collect();
                let wsc: Vec<f32> = (0..n * nb).map(|_| rng.scale()).collect();
                let w = BlockMatrixBuf::from_codes(n, k, &wc, &wsc);
                let mut want = vec![f32::NAN; m * n];
                gemm_q8_f32(Q8Kernel::Portable, &Q8Rows { m, k, codes: &ac, wide: &[], scales: &asc }, &w.view(), &mut want);
                for lane in &lanes {
                    let (mut lc, mut lw) = (ac.clone(), vec![0i16; m * k]);
                    finish(lane.quant, m, k, &mut lc, &mut lw);
                    for pool in &pools {
                        let mut got = vec![f32::NAN; m * n];
                        pool.install(|| gemm_through(lane, &Q8Rows { m, k, codes: &lc, wide: &lw, scales: &asc }, &w.view(), &mut got));
                        let bad = want.iter().zip(&got).position(|(a, b)| a.to_bits() != b.to_bits());
                        assert!(bad.is_none(), "lane {} a={fill_a} w={fill_w} n={n} k={k} m={m} differs at {bad:?}", lane.name);
                        cases += 1;
                    }
                }
            }
        }
    }
    let names: Vec<_> = lanes.iter().map(|l| l.name).collect();
    println!("Q8_VNNI_LANES_TESTED lanes={} cases={cases} names={}", lanes.len(), names.join(","));
}
