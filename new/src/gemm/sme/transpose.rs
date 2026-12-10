// Rows that lie `pitch` bytes apart, each contiguous over k (a frame-major input, the rows of a matrix), turned into what the
// tile reads: the rows side by side at each k. Through ZA in streaming mode, 16 k steps at a time: the rows go in as horizontal
// slices and come out as vertical ones, so the scratch is written by the unit that reads it next.
use core::arch::asm;

// at most this many rows, 16 in each ZA tile
pub const ROWS: usize = 64;

// `to` + kk * `step` bytes holds element kk of rows 0 .. `rows`, read from `from` + r * `pitch` bytes + 4 kk
#[repr(C)]
pub struct Turn {
    pub from: *const f32,
    pub pitch: isize,
    pub rows: usize,
    pub len: usize,
    pub to: *mut f32,
    pub step: isize,
}

// the rows of one tile in: x13 counts the rows still to load, x11 walks them
macro_rules! rows_in {
    ($tile:literal) => {
        concat!(
            "cbz x13, 4f\n",
            "cmp x13, #16\n",
            "csel x15, x13, x8, lo\n",
            "sub x13, x13, x15\n",
            "mov w12, #0\n",
            "3:\n",
            "ld1w {{",
            $tile,
            "h.s[w12, 0]}}, p1/z, [x11]\n",
            "add x11, x11, x2\n",
            "add w12, w12, #1\n",
            "cmp x12, x15\n",
            "b.lo 3b\n",
        )
    };
}

// Safety: SME with 512-bit streaming vectors and ZA off on entry (off again on return); 1 <= `rows` <= ROWS, `len` >= 1; every
// row readable over `len` floats; `to` writable over `rows` floats at each of `len` steps. Registers as in `tile`.
#[inline(never)]
pub unsafe fn transpose(turn: *const Turn) {
    asm!(
        ".arch_extension sme",
        "smstart",
        "ldp x1, x2, [x0]",
        "ldp x3, x4, [x0, #16]",
        "ldp x14, x6, [x0, #32]",
        "mov x7, #0",
        "mov x8, #16",
        "mov x9, #32",
        "mov x10, #48",
        // p4 to p7: the rows each tile holds
        "whilelo p4.s, xzr, x3",
        "whilelo p5.s, x8, x3",
        "whilelo p6.s, x9, x3",
        "whilelo p7.s, x10, x3",
        // 16 k steps from x7: p1 those inside the rows
        "2:",
        "whilelo p1.s, x7, x4",
        "add x11, x1, x7, lsl #2",
        "mov x13, x3",
        rows_in!("za0"),
        rows_in!("za1"),
        rows_in!("za2"),
        rows_in!("za3"),
        "4:",
        "sub x15, x4, x7",
        "cmp x15, #16",
        "csel x15, x15, x8, lo",
        "mov w12, #0",
        "5:",
        "st1w {{za0v.s[w12, 0]}}, p4, [x14]",
        "st1w {{za1v.s[w12, 0]}}, p5, [x14, x8, lsl #2]",
        "st1w {{za2v.s[w12, 0]}}, p6, [x14, x9, lsl #2]",
        "st1w {{za3v.s[w12, 0]}}, p7, [x14, x10, lsl #2]",
        "add x14, x14, x6",
        "add w12, w12, #1",
        "cmp x12, x15",
        "b.lo 5b",
        "add x7, x7, #16",
        "cmp x7, x4",
        "b.lo 2b",
        "smstop",
        inout("x0") turn => _,
        // x1 to x17, every v register (all of z), every p register and ffr
        clobber_abi("C"),
        options(nostack),
    );
}
