use super::*;

fn noise(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    ((*seed >> 40) as f32 / (1u32 << 24) as f32 - 0.5) * 2.0
}

// the plain sum: k in order from 0.0, one product then one add
fn plain(x: &[f32], sx: usize, b: &[f32], ldb: usize, sb: usize, k: usize, j: usize) -> f32 {
    let mut s = 0f32;
    for kk in 0..k {
        s += x[kk * sx] * b[kk * ldb + j * sb];
    }
    s
}

fn close(got: f32, want: f32, scale: f32) {
    // the default build is the plain sum to the bit, the direct kernel and the tiles alike
    if crate::simd::FUSED {
        assert!((got - want).abs() <= 2e-6 * scale.max(1.0), "{got} {want}");
    } else {
        assert_eq!(got.to_bits(), want.to_bits());
    }
}

#[test]
fn one_row_as_the_plain_sum() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    for case in 0..4000 {
        let (k, n) = (1 + case % 53, 1 + (case * 7) % 67);
        let (sx, ldb) = (1 + case % 3, n + case % 5);
        let x: Vec<f32> = (0..k * sx).map(|_| noise(&mut seed)).collect();
        let b: Vec<f32> = (0..k * ldb).map(|_| noise(&mut seed)).collect();
        // a guard on each side of the row: nothing written past n
        let mut out = vec![7.5f32; n + 8];
        unsafe { row(Row { p: x.as_ptr(), s: sx as isize }, b.as_ptr(), ldb, k, n, out.as_mut_ptr().add(4)) };
        assert!(out[..4].iter().chain(&out[n + 4..]).all(|&v| v == 7.5));
        for j in 0..n {
            close(out[4 + j], plain(&x, sx, &b, ldb, 1, k, j), k as f32);
        }
    }
}

// the direct kernel gives the bits of the 4-lane tile's one-row product on every target, narrow outputs (n < 4) among them
#[test]
fn one_row_as_the_tile() {
    let mut seed = 0x1234_5678_9abc_def1u64;
    for case in 0..4000 {
        let (k, n) = (1 + case % 53, 1 + (case * 7) % 67);
        let (sx, ldb) = (1 + case % 3, n + case % 5);
        let x: Vec<f32> = (0..k * sx).map(|_| noise(&mut seed)).collect();
        let b: Vec<f32> = (0..k * ldb).map(|_| noise(&mut seed)).collect();
        let mut got = vec![0f32; n];
        let mut want = vec![f32::NAN; n];
        let rows = gemm::Rows { rows: |_: usize| Row { p: x.as_ptr(), s: sx as isize }, k };
        unsafe {
            row(Row { p: x.as_ptr(), s: sx as isize }, b.as_ptr(), ldb, k, n, got.as_mut_ptr());
            gemm::sse(&rows, 1, &gemm::pack(&b, k, n, ldb, 0), k, n, &mut |_: usize, j: usize, v: f32| want[j] = v);
        }
        for j in 0..n {
            assert_eq!(got[j].to_bits(), want[j].to_bits(), "k {k}, n {n}, column {j}: {} {}", got[j], want[j]);
        }
    }
}

// through `product`: one row goes direct, more rows or a strided b through the packed tile; both agree with the plain sum
#[test]
fn batch_element_as_the_plain_sum() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    for (m, k, n, sb) in [(1usize, 16usize, 47usize, 1usize), (1, 47, 16, 1), (1, 5, 3, 1), (3, 16, 47, 1), (1, 9, 21, 2), (2, 7, 5, 2)] {
        let (ldx, ldb) = (k + 3, n * sb + 2);
        let (xo, yo, oo) = (0, m * ldx, m * ldx + k * ldb);
        let scratch = oo + m * n;
        let mut a: Vec<f32> = (0..scratch + n.div_ceil(gemm::PANEL) * gemm::PANEL * k).map(|_| noise(&mut seed)).collect();
        let before = a.clone();
        unsafe { product(a.as_mut_ptr(), [xo, ldx, 1], [yo, ldb, sb], [oo, n], [m, k, n], scratch) };
        for i in 0..m {
            for j in 0..n {
                close(a[oo + i * n + j], plain(&before[xo + i * ldx..], 1, &before[yo..], ldb, sb, k, j), k as f32);
            }
        }
    }
}
