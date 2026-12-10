// Lanes moved between vectors, no arithmetic: written through arrays, which the compiler turns into the target's shuffles.
use crate::simd::F32x4;

#[inline(always)]
fn lanes(v: F32x4) -> [f32; 4] {
    let mut a = [0f32; 4];
    unsafe { v.store(a.as_mut_ptr()) };
    a
}

#[inline(always)]
fn pack(a: [f32; 4]) -> F32x4 {
    unsafe { F32x4::load(a.as_ptr()) }
}

// eight interleaved values (a then b): the four at even places, the four at odd places
#[inline(always)]
pub fn unzip(a: F32x4, b: F32x4) -> (F32x4, F32x4) {
    let (a, b) = (lanes(a), lanes(b));
    (pack([a[0], a[2], b[0], b[2]]), pack([a[1], a[3], b[1], b[3]]))
}

// the lanes last to first
#[inline(always)]
pub fn reversed(v: F32x4) -> F32x4 {
    let v = lanes(v);
    pack([v[3], v[2], v[1], v[0]])
}

// lane i of each of the four, side by side
#[inline(always)]
pub fn transpose(v: [F32x4; 4]) -> [F32x4; 4] {
    let v = v.map(lanes);
    [0, 1, 2, 3].map(|i| pack([v[0][i], v[1][i], v[2][i], v[3][i]]))
}
