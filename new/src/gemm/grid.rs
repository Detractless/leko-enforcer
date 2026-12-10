// Where a tile's sums go. A closure takes them one at a time, anywhere. A `Grid` is the m by n sums as plain memory: the 4-lane
// paths store four columns of a row at once where its columns are contiguous (at k = 48 the 64 single stores of a 4 by 16 tile
// cost about a fifth of it), and the SME tile stores whole rows or columns of ZA (`gemm::run_into`).
use crate::simd::F32x4;

pub trait Out {
    unsafe fn one(&mut self, i: usize, j: usize, v: f32);

    // four sums of row i from column j on, to the columns that exist (j + l < n)
    #[inline(always)]
    unsafe fn four(&mut self, i: usize, j: usize, n: usize, v: F32x4) {
        let mut lanes = [0f32; 4];
        v.store(lanes.as_mut_ptr());
        for (l, &x) in lanes.iter().enumerate() {
            if j + l < n {
                self.one(i, j + l, x);
            }
        }
    }
}

impl<F: FnMut(usize, usize, f32)> Out for F {
    #[inline(always)]
    unsafe fn one(&mut self, i: usize, j: usize, v: f32) {
        self(i, j, v)
    }
}

// sum (i, j) at p + i * row + j * col
#[derive(Clone, Copy)]
pub struct Grid {
    pub p: *mut f32,
    pub row: isize,
    pub col: isize,
}

impl Out for Grid {
    #[inline(always)]
    unsafe fn one(&mut self, i: usize, j: usize, v: f32) {
        *self.p.offset(i as isize * self.row + j as isize * self.col) = v;
    }

    #[inline(always)]
    unsafe fn four(&mut self, i: usize, j: usize, n: usize, v: F32x4) {
        if self.col == 1 && j + 4 <= n {
            return v.store(self.p.offset(i as isize * self.row).add(j));
        }
        let mut lanes = [0f32; 4];
        v.store(lanes.as_mut_ptr());
        for (l, &x) in lanes.iter().enumerate().take(n.saturating_sub(j)) {
            self.one(i, j + l, x);
        }
    }
}

#[cfg(test)]
mod tests;
