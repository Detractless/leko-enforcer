use super::super::{pack, run, run_into, Grid, Row, Rows};

// a grid holds what the closure gets one by one, whether its rows go out four columns at a time (col 1) or cell by cell,
// and nothing between or past its cells moves
#[test]
fn grid_as_the_closure() {
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for shape in 0..900 {
        let (m, k, n) = (1 + (next() % 9) as usize, 1 + (next() % 20) as usize, 1 + (next() % 41) as usize);
        // contiguous rows with a gap after each, contiguous columns, neither
        let (row, col) = [(n + (next() % 3) as usize, 1), (1, m + (next() % 3) as usize), (2 * n + 1, 2)][shape % 3];
        let a: Vec<f32> = (0..m * k).map(|_| (next() % 2001) as f32 / 1000.0 - 1.0).collect();
        let b: Vec<f32> = (0..k * n).map(|_| (next() % 2001) as f32 / 1000.0 - 1.0).collect();
        let packed = pack(&b, k, n, n, 0);
        let src = Rows { rows: |i: usize| Row { p: unsafe { a.as_ptr().add(i * k) }, s: 1 }, k };
        let mut want = vec![9.5f32; (m - 1) * row + (n - 1) * col + 5];
        let mut got = want.clone();
        unsafe {
            run(&src, m, &packed, k, n, |i, j, v| want[i * row + j * col] = v);
            run_into(&src, m, &packed, k, n, Grid { p: got.as_mut_ptr(), row: row as isize, col: col as isize });
        }
        assert!(want.iter().zip(&got).all(|(x, y)| x.to_bits() == y.to_bits()), "{m} x {k} x {n}, row {row}, col {col}");
        let cells = (0..m * n).filter(|at| want[at / n * row + at % n * col] != 9.5).count();
        assert_eq!(want.iter().filter(|&&v| v != 9.5).count(), cells, "a sum landed outside the grid");
    }
}
