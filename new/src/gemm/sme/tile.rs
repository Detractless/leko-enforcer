// The streaming-mode part of the SME kernel: one `asm!` block from `smstart` to `smstop`, so no Rust code (and no NEON) runs in
// streaming mode. The four ZA tiles hold 32 rows by 32 columns of sums: tile 0 rows 0..15 by columns 0..15, tile 1 the same rows
// by columns 16..31, tiles 2 and 3 rows 16..31. One `fmopa` adds a 16 by 16 fused outer product to a tile.
use core::arch::asm;

pub const SIDE: usize = 32;

// One segment of k for a block of 32 rows: row r reads a + 4 r + kk * step bytes where load[r] is set (zeros elsewhere) and
// takes the products where sum[r] is set. `first` counts floats into each panel.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Seg {
    pub a: *const f32,
    pub step: isize,
    pub first: usize,
    pub len: usize,
    pub load: [u8; SIDE],
    pub sum: [u8; SIDE],
}

const _: () = assert!(core::mem::size_of::<Seg>() == 96);

// Where the sums go: slices of 32 floats, `step` bytes apart, the first `lanes` floats of each written. Flat: slice r is row r
// (`first` rows from tiles 0 and 1, then `second` rows from tiles 2 and 3). Upright: slice c is column c (`first` columns from
// tiles 0 and 2, then `second` from tiles 1 and 3). `second` > 0 only with `first` = 16.
#[repr(C)]
pub struct Store {
    pub p: *mut f32,
    pub step: isize,
    pub first: usize,
    pub second: usize,
    pub lanes: usize,
    pub upright: usize,
}

#[repr(C, align(64))]
struct Lanes([u32; 32]);

// two panels of 8 columns loaded at k and k + 1 (16 floats each) into the 16 columns at k, then the 16 at k + 1
static PICK: Lanes = Lanes([0, 1, 2, 3, 4, 5, 6, 7, 16, 17, 18, 19, 20, 21, 22, 23, 8, 9, 10, 11, 12, 13, 14, 15, 24, 25, 26, 27, 28, 29, 30, 31]);

// The streaming vector length in bytes. Safety: a CPU with SME (`rdsvl` is defined in either mode there).
pub unsafe fn vector_bytes() -> u64 {
    let bytes: u64;
    asm!(".arch_extension sme", "rdsvl {x}, #1", x = out(reg) bytes, options(nomem, nostack, preserves_flags));
    bytes
}

// Whether some caller up the stack has ZA on (its sums would be ours to lose) or is in streaming mode. Safety: a CPU with SME.
pub unsafe fn in_use() -> bool {
    let state: u64;
    asm!(".arch_extension sme", "mrs {x}, SVCR", x = out(reg) state, options(nomem, nostack, preserves_flags));
    // bit 0 streaming mode, bit 1 ZA
    state & 3 != 0
}

// The 32 by 32 sums of `count` segments against four panels of 8 columns, written as `to` says.
// Safety: SME with 512-bit streaming vectors and ZA off on entry (it is off again on return); `count` >= 1; each segment readable
// as `Seg` says; each panel of `b` readable over every segment (16 floats at an even k step, 8 at a last odd one); `to` writable.
// The compiler saves what the block names as clobbered, d8 to d15 among them: smstart and smstop zero every z and p register.
#[inline(never)]
pub unsafe fn tile(segs: *const Seg, count: usize, b: *const [*const f32; 4], to: *const Store) {
    asm!(
        ".arch_extension sme",
        "smstart",
        "ptrue p0.s",
        "ptrue p1.s, vl8",
        "ld1w {{z30.s}}, p0/z, [x4]",
        "ld1w {{z31.s}}, p0/z, [x4, #1, mul vl]",
        "ldp x9, x10, [x2]",
        "ldp x11, x13, [x2, #16]",
        // one segment: p2, p3 the rows that load, p4, p5 the rows that sum
        "2:",
        "ldp x5, x6, [x0]",
        "ldp x8, x14, [x0, #16]",
        "ld1b {{z16.s}}, p0/z, [x0, #2, mul vl]",
        "ld1b {{z17.s}}, p0/z, [x0, #3, mul vl]",
        "ld1b {{z18.s}}, p0/z, [x0, #4, mul vl]",
        "ld1b {{z19.s}}, p0/z, [x0, #5, mul vl]",
        "cmpne p2.s, p0/z, z16.s, #0",
        "cmpne p3.s, p0/z, z17.s, #0",
        "cmpne p4.s, p0/z, z18.s, #0",
        "cmpne p5.s, p0/z, z19.s, #0",
        "lsr x7, x14, #1",
        "cbz x7, 4f",
        // two k steps: each tile takes two products, the four tiles hide the latency of one
        "3:",
        "ld1w {{z0.s}}, p2/z, [x5]",
        "ld1w {{z1.s}}, p3/z, [x5, #1, mul vl]",
        "add x5, x5, x6",
        "ld1w {{z2.s}}, p2/z, [x5]",
        "ld1w {{z3.s}}, p3/z, [x5, #1, mul vl]",
        "add x5, x5, x6",
        "ld1w {{z4.s}}, p0/z, [x9, x8, lsl #2]",
        "ld1w {{z5.s}}, p0/z, [x10, x8, lsl #2]",
        "ld1w {{z6.s}}, p0/z, [x11, x8, lsl #2]",
        "ld1w {{z7.s}}, p0/z, [x13, x8, lsl #2]",
        "add x8, x8, #16",
        "tbl z8.s, {{z4.s, z5.s}}, z30.s",
        "tbl z9.s, {{z6.s, z7.s}}, z30.s",
        "tbl z10.s, {{z4.s, z5.s}}, z31.s",
        "tbl z11.s, {{z6.s, z7.s}}, z31.s",
        "fmopa za0.s, p4/m, p0/m, z0.s, z8.s",
        "fmopa za1.s, p4/m, p0/m, z0.s, z9.s",
        "fmopa za2.s, p5/m, p0/m, z1.s, z8.s",
        "fmopa za3.s, p5/m, p0/m, z1.s, z9.s",
        "fmopa za0.s, p4/m, p0/m, z2.s, z10.s",
        "fmopa za1.s, p4/m, p0/m, z2.s, z11.s",
        "fmopa za2.s, p5/m, p0/m, z3.s, z10.s",
        "fmopa za3.s, p5/m, p0/m, z3.s, z11.s",
        "subs x7, x7, #1",
        "b.ne 3b",
        "4:",
        // a last odd k step: 8 floats of each panel
        "tbz x14, #0, 5f",
        "ld1w {{z0.s}}, p2/z, [x5]",
        "ld1w {{z1.s}}, p3/z, [x5, #1, mul vl]",
        "ld1w {{z4.s}}, p1/z, [x9, x8, lsl #2]",
        "ld1w {{z5.s}}, p1/z, [x10, x8, lsl #2]",
        "ld1w {{z6.s}}, p1/z, [x11, x8, lsl #2]",
        "ld1w {{z7.s}}, p1/z, [x13, x8, lsl #2]",
        "tbl z8.s, {{z4.s, z5.s}}, z30.s",
        "tbl z9.s, {{z6.s, z7.s}}, z30.s",
        "fmopa za0.s, p4/m, p0/m, z0.s, z8.s",
        "fmopa za1.s, p4/m, p0/m, z0.s, z9.s",
        "fmopa za2.s, p5/m, p0/m, z1.s, z8.s",
        "fmopa za3.s, p5/m, p0/m, z1.s, z9.s",
        "5:",
        "add x0, x0, #96",
        "subs x1, x1, #1",
        "b.ne 2b",
        // the store: p2 the first 16 lanes of a slice that are written, p3 the last 16
        "ldp x5, x6, [x3]",
        "ldp x7, x8, [x3, #16]",
        "ldp x9, x10, [x3, #32]",
        "mov x11, #16",
        "whilelo p2.s, xzr, x9",
        "whilelo p3.s, x11, x9",
        "mov w12, #0",
        "cbnz x10, 8f",
        "6:",
        "st1w {{za0h.s[w12, 0]}}, p2, [x5]",
        "st1w {{za1h.s[w12, 0]}}, p3, [x5, x11, lsl #2]",
        "add x5, x5, x6",
        "add w12, w12, #1",
        "cmp x12, x7",
        "b.lo 6b",
        "cbz x8, 20f",
        "mov w12, #0",
        "7:",
        "st1w {{za2h.s[w12, 0]}}, p2, [x5]",
        "st1w {{za3h.s[w12, 0]}}, p3, [x5, x11, lsl #2]",
        "add x5, x5, x6",
        "add w12, w12, #1",
        "cmp x12, x8",
        "b.lo 7b",
        "b 20f",
        "8:",
        "st1w {{za0v.s[w12, 0]}}, p2, [x5]",
        "st1w {{za2v.s[w12, 0]}}, p3, [x5, x11, lsl #2]",
        "add x5, x5, x6",
        "add w12, w12, #1",
        "cmp x12, x7",
        "b.lo 8b",
        "cbz x8, 20f",
        "mov w12, #0",
        "9:",
        "st1w {{za1v.s[w12, 0]}}, p2, [x5]",
        "st1w {{za3v.s[w12, 0]}}, p3, [x5, x11, lsl #2]",
        "add x5, x5, x6",
        "add w12, w12, #1",
        "cmp x12, x8",
        "b.lo 9b",
        "20:",
        "smstop",
        inout("x0") segs => _,
        inout("x1") count => _,
        inout("x2") b => _,
        inout("x3") to => _,
        inout("x4") PICK.0.as_ptr() => _,
        // x5 to x17, every v register (all of z), every p register and ffr
        clobber_abi("C"),
        options(nostack),
    );
}
