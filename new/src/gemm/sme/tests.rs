use super::super::{pack, span, sse};
use super::*;

fn random(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

// a 1-D convolution: tap t of row i reads position i * hop + t - pad (zeros outside the input), element (x, c) at x * apart + c * wide
struct Taps {
    a: *const f32,
    cin: usize,
    taps: usize,
    width: usize,
    hop: usize,
    pad: usize,
    apart: usize,
    wide: isize,
}

impl Source for Taps {
    fn segs(&self) -> usize {
        self.taps
    }

    unsafe fn seg(&self, s: usize, i0: usize, rows: &mut [Row]) -> (usize, usize) {
        let mut any = false;
        for (r, row) in rows.iter_mut().enumerate() {
            let x = (i0 + r) * self.hop + s;
            *row = if x >= self.pad && x - self.pad < self.width {
                any = true;
                Row { p: self.a.add((x - self.pad) * self.apart), s: self.wide }
            } else {
                NO_ROW
            };
        }
        (s * self.cin, if any { self.cin } else { 0 })
    }
}

// the SME tile (NEON for the rows it leaves) and NEON alone. The tile writes through the closure (layout 0), into a grid with
// contiguous rows (1), contiguous columns (2) or neither (3): the first vector is that grid, cells between its elements untouched.
unsafe fn both<S: Source>(src: &S, m: usize, k: usize, n: usize, packed: &[f32], layout: usize) -> (Vec<f32>, Vec<f32>, usize) {
    let (row, col) = [(n, 1), (n + 2, 1), (1, m + 2), (2, 2 * m + 1)][layout];
    let mut y = vec![f32::NAN; m * n];
    sse(src, m, packed, k, n, &mut |i: usize, j: usize, v: f32| y[i * n + j] = v);
    let mut x = vec![f32::from_bits(0xfff8_1234); (m - 1) * row + (n - 1) * col + 1];
    let mut want = x.clone();
    for (at, v) in y.iter().enumerate() {
        want[at / n * row + at % n * col] = *v;
    }
    let to = Grid { p: x.as_mut_ptr(), row: row as isize, col: col as isize };
    let mut out = |i: usize, j: usize, v: f32| *to.p.add(i * row + j * col) = v;
    let done = sweep(src, m, packed, k, n, 0, (layout != 0).then_some(to), &mut out);
    span(src, done, m, packed, k, n, &mut out);
    (x, want, done)
}

// a test that cannot run says so: a pass on a CPU without SME proves nothing about the tile
fn skipped(test: &str) -> bool {
    if !available() {
        eprintln!("SKIPPED {test}: this CPU has no SME with 512-bit vectors, the tile did not run");
    }
    !available()
}

// every shape gives the bits of the NEON path: padding taps, rows that are not consecutive, odd k, ragged n, a last single row
#[test]
fn equals_neon_on_12000_random_shapes() {
    if skipped("equals_neon_on_12000_random_shapes") {
        return;
    }
    let mut state = 0x9e3779b97f4a7c15u64;
    let (mut taken, mut cells, mut turned, mut took) = (0usize, 0usize, 0usize, 0usize);
    for shape in 0..12_000 {
        let mut pick = |from: usize, to: usize| from + (random(&mut state) % (to - from + 1) as u64) as usize;
        let big = shape % 400 == 0;
        let (m, n) = (pick(1, if big { 200 } else { 70 }), pick(1, if big { 140 } else { 70 }));
        let (taps, cin) = (pick(1, 5), pick(1, if big { 90 } else { 24 }));
        let (pad, hop) = (pick(0, taps), if pick(0, 9) == 0 { 2 } else { 1 });
        let width = pick(1, m * hop + 3);
        // frame-major (positions apart, contiguous over the channels) or channel-major (consecutive positions are consecutive elements)
        let (apart, wide) = if pick(0, 2) == 0 { (cin + pick(0, 2), 1) } else { (1, width + pick(0, 3)) };
        turned += (wide == 1) as usize;
        let k = taps * cin;
        let a: Vec<f32> = (0..cin * width.max(wide) + width * apart.max(cin)).map(|_| (random(&mut state) % 2001) as f32 * 0.001 - 1.0).collect();
        let b: Vec<f32> = (0..k * n).map(|_| (random(&mut state) % 2001) as f32 * 0.001 - 1.0).collect();
        let packed = pack(&b, k, n, n, 0);
        let src = Taps { a: a.as_ptr(), cin, taps, width, hop, pad, apart, wide: wide as isize };
        let (x, y, done) = unsafe { both(&src, m, k, n, &packed, shape % 4) };
        taken += done * n;
        took += (wide == 1 && done != 0) as usize;
        cells += m * n;
        for (i, (p, q)) in x.iter().zip(&y).enumerate() {
            assert_eq!(p.to_bits(), q.to_bits(), "shape {shape}: {m}x{k}x{n}, taps {taps}, pad {pad}, hop {hop}, at {i}: {p} {q}");
        }
    }
    assert!(taken * 2 > cells, "the tile took {taken} of {cells} sums");
    assert!(took * 2 > turned, "the tile took {took} of {turned} frame-major shapes");
}

// Through the entries the kernels call (`run` and `gemm::run_into`, with the real gate): a product under the gate is left to
// NEON, one over it goes to the tile, a caller with ZA on keeps it, and each way the grid holds the bits of the NEON path.
#[test]
fn gates_as_the_kernels_enter() {
    if skipped("gates_as_the_kernels_enter") {
        return;
    }
    // (rows, k, columns, rows the tile takes): 48 * 32 * 32 is the gate itself; a block of 8 more rows is under it
    for (m, k, n, takes) in [(32usize, 48usize, 32usize, 32usize), (32, 47, 32, 0), (40, 64, 40, 32), (33, 96, 70, 32), (8, 64, 32, 0), (64, 48, 31, 0), (64, 50, 32, 64)] {
        let far = m + 3;
        let a: Vec<f32> = (0..k * far).map(|i| (i % 13) as f32 * 0.07 - 0.4).collect();
        let b: Vec<f32> = (0..k * n).map(|i| (i % 11) as f32 * 0.03 - 0.15).collect();
        let packed = pack(&b, k, n, n, 0);
        // channel-major: row i is elements i, i + far, ..
        let src = crate::gemm::Rows { rows: |i: usize| Row { p: unsafe { a.as_ptr().add(i) }, s: far as isize }, k };
        let mut want = vec![f32::NAN; m * n];
        let mut got = vec![f32::NAN; m * n];
        let mut held = vec![f32::NAN; m * n];
        let grid = |v: &mut Vec<f32>| Grid { p: v.as_mut_ptr(), row: n as isize, col: 1 };
        unsafe {
            sse(&src, m, &packed, k, n, &mut |i: usize, j: usize, v: f32| want[i * n + j] = v);
            let mut probe = grid(&mut got);
            assert_eq!(run(&src, m, &packed, k, n, Some(probe), &mut probe), takes, "{m}x{k}x{n}");
            got.fill(f32::NAN);
            crate::gemm::run_into(&src, m, &packed, k, n, grid(&mut got));
            // ZA on in the caller: the tile stands back, the sums are NEON's, ZA is still on after
            core::arch::asm!(".arch_extension sme", "smstart za", options(nomem, nostack));
            let mut probe = grid(&mut held);
            let taken = run(&src, m, &packed, k, n, Some(probe), &mut probe);
            crate::gemm::run_into(&src, m, &packed, k, n, grid(&mut held));
            let still = tile::in_use();
            core::arch::asm!(".arch_extension sme", "smstop za", options(nomem, nostack));
            assert!(taken == 0 && still, "{m}x{k}x{n}: took {taken} rows with ZA on, on after {still}");
            assert!(!tile::in_use());
        }
        for at in 0..m * n {
            assert_eq!(got[at].to_bits(), want[at].to_bits(), "{m}x{k}x{n} at {at}");
            assert_eq!(held[at].to_bits(), want[at].to_bits(), "{m}x{k}x{n} at {at}, ZA on");
        }
    }
}

#[repr(C)]
struct Saved {
    x: [u64; 10],
    d: [u64; 8],
}

struct Call {
    turn: Turn,
    seg: Seg,
    panels: [*const f32; 4],
    to: Store,
}

extern "C" fn enter(call: *const Call) {
    // Safety: `call` is the one built in the test below
    unsafe {
        transpose::transpose(&(*call).turn);
        tile::tile(&(*call).seg, 1, &(*call).panels, &(*call).to)
    }
}

// x19 to x28 and d8 to d15 belong to the caller: poisoned before the transposer and the tile, read back after them
#[test]
fn keeps_the_callers_registers() {
    if skipped("keeps_the_callers_registers") {
        return;
    }
    let (k, apart) = (37usize, 40usize);
    let a: Vec<f32> = (0..SIDE * apart).map(|i| (i % 7) as f32 * 0.1 - 0.3).collect();
    let mut turned = vec![0f32; k * SIDE];
    let b: Vec<f32> = (0..k * 32).map(|i| (i % 5) as f32 * 0.01 - 0.02).collect();
    let packed = pack(&b, k, 32, 32, 0);
    let mut sums = [0f32; SIDE * SIDE];
    let call = Call {
        turn: Turn { from: a.as_ptr(), pitch: apart as isize * 4, rows: SIDE, len: k, to: turned.as_mut_ptr(), step: SIDE as isize * 4 },
        seg: Seg { a: turned.as_ptr(), step: SIDE as isize * 4, first: 0, len: k, load: [1; SIDE], sum: [1; SIDE] },
        panels: core::array::from_fn(|p| unsafe { packed.as_ptr().add(p * k * PANEL) }),
        to: Store { p: sums.as_mut_ptr(), step: SIDE as isize * 4, first: 16, second: 16, lanes: 32, upright: 0 },
    };
    let before = Saved { x: core::array::from_fn(|i| 0x5a5a_0000_1111_0000 + i as u64), d: core::array::from_fn(|i| 0x7ff8_dead_beef_0000 + i as u64) };
    let mut after = Saved { x: [0; 10], d: [0; 8] };
    let entry: extern "C" fn(*const Call) = enter;
    unsafe {
        core::arch::asm!(
            "sub sp, sp, #160",
            "stp x19, x20, [sp]",
            "stp x21, x22, [sp, #16]",
            "stp x23, x24, [sp, #32]",
            "stp x25, x26, [sp, #48]",
            "stp x27, x28, [sp, #64]",
            "stp d8, d9, [sp, #80]",
            "stp d10, d11, [sp, #96]",
            "stp d12, d13, [sp, #112]",
            "stp d14, d15, [sp, #128]",
            "str x9, [sp, #144]",
            "ldp x19, x20, [x8]",
            "ldp x21, x22, [x8, #16]",
            "ldp x23, x24, [x8, #32]",
            "ldp x25, x26, [x8, #48]",
            "ldp x27, x28, [x8, #64]",
            "ldp d8, d9, [x8, #80]",
            "ldp d10, d11, [x8, #96]",
            "ldp d12, d13, [x8, #112]",
            "ldp d14, d15, [x8, #128]",
            "blr x10",
            "ldr x9, [sp, #144]",
            "stp x19, x20, [x9]",
            "stp x21, x22, [x9, #16]",
            "stp x23, x24, [x9, #32]",
            "stp x25, x26, [x9, #48]",
            "stp x27, x28, [x9, #64]",
            "stp d8, d9, [x9, #80]",
            "stp d10, d11, [x9, #96]",
            "stp d12, d13, [x9, #112]",
            "stp d14, d15, [x9, #128]",
            "ldp x19, x20, [sp]",
            "ldp x21, x22, [sp, #16]",
            "ldp x23, x24, [sp, #32]",
            "ldp x25, x26, [sp, #48]",
            "ldp x27, x28, [sp, #64]",
            "ldp d8, d9, [sp, #80]",
            "ldp d10, d11, [sp, #96]",
            "ldp d12, d13, [sp, #112]",
            "ldp d14, d15, [sp, #128]",
            "add sp, sp, #160",
            inout("x0") &call => _,
            inout("x8") &before => _,
            inout("x9") &mut after => _,
            inout("x10") entry => _,
            clobber_abi("C"),
        );
    }
    assert_eq!(after.x, before.x, "x19 to x28");
    assert_eq!(after.d, before.d, "d8 to d15");
    assert!(!unsafe { tile::in_use() }, "ZA or streaming mode left on");
    // and both did run: the last row, column 0
    let want = (0..k).fold(0f32, |s, kk| a[31 * apart + kk].mul_add(b[kk * 32], s));
    assert_eq!(sums[31 * SIDE].to_bits(), want.to_bits());
}

// (rows, taps, channels in, columns, frame-major): each product, then its sums read once as the next kernel would
#[test]
#[ignore]
fn speed() {
    if skipped("speed") {
        return;
    }
    let shapes = [(196usize, 1usize, 768usize, 512usize, false), (196, 1, 256, 256, false), (196, 5, 80, 256, true), (49, 1, 768, 128, false), (33, 1, 96, 48, false), (33, 1, 96, 48, true)];
    let small = [(33, 1, 48, 144, true), (33, 1, 16, 8, false), (32, 1, 64, 32, false), (32, 1, 16, 32, false), (8, 1, 64, 32, false)];
    for (m, taps, cin, n, frames) in shapes.into_iter().chain(small) {
        let (k, far) = (taps * cin, m + 3);
        let a: Vec<f32> = (0..cin * far.max(m)).map(|i| (i % 7) as f32 * 0.1 - 0.3).collect();
        let b: Vec<f32> = (0..k * n).map(|i| (i % 5) as f32 * 0.01 - 0.02).collect();
        let packed = pack(&b, k, n, n, 0);
        let (apart, wide) = if frames { (cin, 1) } else { (1, far as isize) };
        let src = Taps { a: a.as_ptr(), cin, taps, width: m, hop: 1, pad: taps / 2, apart, wide };
        let mut out = vec![0f32; m * n];
        let to = Grid { p: out.as_mut_ptr(), row: 1, col: m as isize };
        let reps = (400_000_000 / (m * k * n)).max(1);
        let mut best = [f64::MAX; 2];
        let mut read = 0f32;
        for _ in 0..5 {
            let t = std::time::Instant::now();
            for _ in 0..reps {
                unsafe {
                    let done = sweep(&src, m, &packed, k, n, 0, Some(to), &mut |i: usize, j: usize, v: f32| *to.p.add(j * m + i) = v);
                    span(&src, done, m, &packed, k, n, &mut |i: usize, j: usize, v: f32| *to.p.add(j * m + i) = v);
                    read += (0..m * n).map(|i| *to.p.add(i)).sum::<f32>();
                }
            }
            best[0] = best[0].min(t.elapsed().as_secs_f64());
            let t = std::time::Instant::now();
            for _ in 0..reps {
                unsafe {
                    sse(&src, m, &packed, k, n, &mut |i: usize, j: usize, v: f32| *to.p.add(j * m + i) = v);
                    read += (0..m * n).map(|i| *to.p.add(i)).sum::<f32>();
                }
            }
            best[1] = best[1].min(t.elapsed().as_secs_f64());
        }
        let g = (m * k * n * reps) as f64;
        println!("{m}x{k}x{n} frames {frames}: sme {:.1} GMAC/s ({:.2} us), neon {:.1} GMAC/s ({:.2} us) {read}", g / best[0] / 1e9, best[0] / reps as f64 * 1e6, g / best[1] / 1e9, best[1] / reps as f64 * 1e6);
    }
}
