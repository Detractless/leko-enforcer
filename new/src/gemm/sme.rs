// The Apple SME tile of the `fma` build: 32 rows by 32 columns in the four ZA tiles, one `fmopa` (a 16 by 16 fused outer product) per tile and k step.
// Each sum is fused and runs in k order, one sum per output: the same bits as the NEON tiles of two to four rows, so rows that
// the NEON path would take one at a time (its matvec splits the sum in two) are left to it. Taken only when the rows of a block
// are consecutive elements (a channel-major convolution input) or lie evenly apart and are contiguous over k (a frame-major one,
// the rows of a matrix: transposed first, see `transpose`); every other source falls through to NEON. The sums leave ZA straight
// into the output where that is a grid with contiguous rows or columns (`gemm::run_into`).
use core::ffi::{c_char, c_int, c_void};
use core::sync::atomic::{AtomicU8, Ordering};

use super::{Grid, Out, Row, Source, NO_ROW, PANEL, SEGS, ZERO};

mod tile;
mod transpose;
use tile::{Seg, Store, SIDE};
use transpose::Turn;

extern "C" {
    fn sysctlbyname(name: *const c_char, old: *mut c_void, old_len: *mut usize, new: *mut c_void, new_len: usize) -> c_int;
}

static STATE: AtomicU8 = AtomicU8::new(0);

// SME with 512-bit streaming vectors, asked once
#[inline(always)]
pub fn available() -> bool {
    match STATE.load(Ordering::Relaxed) {
        0 => detect(),
        s => s == 2,
    }
}

#[cold]
fn detect() -> bool {
    let mut value = 0u64;
    let mut len = core::mem::size_of::<u64>();
    // Safety: a NUL-terminated name, a buffer of `len` bytes
    let found = unsafe { sysctlbyname(c"hw.optional.arm.FEAT_SME".as_ptr(), &mut value as *mut u64 as *mut c_void, &mut len, core::ptr::null_mut(), 0) } == 0 && value == 1;
    // Safety: asked only where the system reports SME
    let yes = found && unsafe { tile::vector_bytes() } == 64;
    STATE.store(if yes { 2 } else { 1 }, Ordering::Relaxed);
    yes
}

const EMPTY: Seg = Seg { a: &ZERO, step: 0, first: 0, len: 0, load: [0; SIDE], sum: [0; SIDE] };

// floats of scratch for the transposed rows of a block
const TURNED: usize = 4096;

// The segments of rows i0 .. i0 + rows as the tile reads them, and what to transpose into `scratch` first where the rows lie
// apart. None when the rows are neither consecutive elements nor evenly apart.
#[inline(always)]
unsafe fn block<S: Source>(src: &S, i0: usize, rows: usize, table: &mut [Seg; SEGS], scratch: *mut f32) -> Option<(usize, Option<Turn>)> {
    let mut count = 0;
    // floats from one row to the next: the same all over the block
    let mut pitch: Option<isize> = None;
    for s in 0..src.segs() {
        let mut seg = EMPTY;
        let mut anchor: Option<(usize, Row)> = None;
        // four rows at a time, as the NEON path asks: a segment that is padding for all four is skipped for them
        for g in (0..rows).step_by(4) {
            let four = (rows - g).min(4);
            let mut quad = [NO_ROW; 4];
            let (first, len) = src.seg(s, i0 + g, &mut quad[..four]);
            if len == 0 {
                continue;
            }
            if seg.len != 0 && (seg.first, seg.len) != (first * PANEL, len) {
                return None;
            }
            (seg.first, seg.len) = (first * PANEL, len);
            for (r, row) in quad[..four].iter().enumerate() {
                seg.sum[g + r] = 1;
                if row.p == NO_ROW.p && row.s == 0 {
                    continue;
                }
                let (r0, at) = *anchor.get_or_insert((g + r, *row));
                if g + r != r0 {
                    let (apart, over) = ((row.p as isize - at.p as isize) / 4, (g + r - r0) as isize);
                    if row.s != at.s || apart % over != 0 || *pitch.get_or_insert(apart / over) != apart / over {
                        return None;
                    }
                }
                seg.load[g + r] = 1;
            }
        }
        if seg.len != 0 {
            if let Some((r0, at)) = anchor {
                // as for consecutive rows: row r at a + r floats
                (seg.a, seg.step) = (at.p.wrapping_sub(r0), at.s * 4);
            }
            table[count] = seg;
            count += 1;
        }
    }
    match pitch {
        None | Some(1) => Some((count, None)),
        Some(pitch) => turned(&mut table[..count], pitch, scratch).map(|turn| (count, Some(turn))),
    }
}

// Rows `pitch` floats apart, contiguous over k: one transposed copy serves every segment, since a tap of a convolution reads
// the same rows a few places on. The segments are pointed at that copy.
unsafe fn turned(table: &mut [Seg], pitch: isize, scratch: *mut f32) -> Option<Turn> {
    // the rows of a segment that load as bits, and where its row 0 lies
    let rows = |seg: &Seg| seg.load.iter().rev().fold(0u64, |bits, &l| bits << 1 | l as u64);
    let origin = |seg: &Seg| seg.a.wrapping_offset(-(rows(seg).trailing_zeros() as isize) * (pitch - 1));
    let first = *table.iter().find(|seg| rows(seg) != 0)?;
    // each segment's row 0 as a place: rows from the first segment's, then the span of the places that load
    let mut places = [0isize; SEGS];
    let (mut low, mut high) = (isize::MAX, isize::MIN);
    for (seg, place) in table.iter().zip(&mut places) {
        let bits = rows(seg);
        if bits == 0 {
            continue;
        }
        let apart = (origin(seg) as isize - origin(&first) as isize) / 4;
        if pitch < 2 || seg.step != 4 || seg.len != first.len || apart % pitch != 0 {
            return None;
        }
        *place = apart / pitch;
        (low, high) = (low.min(*place + bits.trailing_zeros() as isize), high.max(*place + 63 - bits.leading_zeros() as isize));
    }
    let wide = high.wrapping_sub(low).wrapping_add(1) as usize;
    if wide > transpose::ROWS || wide * first.len > TURNED {
        return None;
    }
    // every place in the span has to be a row that loads somewhere: those are the ones known to be readable
    let mut seen = 0u64;
    for (seg, place) in table.iter_mut().zip(&places) {
        let (bits, skip) = (rows(seg), rows(seg).trailing_zeros() as isize);
        if bits != 0 {
            seen |= bits >> skip << (*place + skip - low);
            // rows of padding may lie before the scratch: they do not load
            (seg.a, seg.step) = (scratch.wrapping_offset(*place - low) as *const f32, wide as isize * 4);
        }
    }
    (seen == u64::MAX >> (64 - wide)).then_some(Turn { from: origin(&first).wrapping_offset(low * pitch), pitch: pitch * 4, rows: wide, len: first.len, to: scratch, step: wide as isize * 4 })
}

// The leading rows of the product, as many as the tile takes: returns how many it wrote (the caller does the rest).
// Safety: as `gemm::run`.
#[inline(always)]
pub unsafe fn run<S: Source>(src: &S, m: usize, b: &[f32], k: usize, n: usize, to: Option<Grid>, out: &mut impl Out) -> usize {
    if k * m.min(SIDE) * n.min(SIDE) < WORTH || src.segs() > SEGS || !available() || tile::in_use() {
        return 0;
    }
    sweep(src, m, b, k, n, WORTH, to, out)
}

// A block of rows goes to the tile from this many products per 32 columns: below it the NEON tile is as fast, since entering
// and leaving streaming mode, the stores from ZA and reading the sums back cost each tile about as much as 300 k steps.
const WORTH: usize = 49152;

// Safety: as `gemm::run`, on a CPU where `available()` holds, ZA off.
// Out of line: its tables (about 22 KB of stack) are then set up only for a product that passed the gate in `run`.
#[inline(never)]
unsafe fn sweep<S: Source>(src: &S, m: usize, b: &[f32], k: usize, n: usize, worth: usize, grid: Option<Grid>, out: &mut impl Out) -> usize {
    let total = n.div_ceil(PANEL);
    let mut table = [EMPTY; SEGS];
    // never zeroed here: a line this core has written costs the SME unit a transfer before it can store to it
    let mut sums = core::mem::MaybeUninit::<[f32; SIDE * SIDE]>::uninit();
    let sums = sums.as_mut_ptr() as *mut f32;
    let mut scratch = core::mem::MaybeUninit::<[f32; TURNED]>::uninit();
    let mut i0 = 0;
    while i0 < m {
        // a last single row is the NEON matvec's
        let rows = match (m - i0).min(SIDE) {
            r if r % 4 == 1 => r - 1,
            r => r,
        };
        if rows == 0 || k * rows * n.min(SIDE) < worth {
            break;
        }
        let Some((count, turn)) = block(src, i0, rows, &mut table, scratch.as_mut_ptr() as *mut f32) else {
            if i0 == 0 {
                return 0;
            }
            super::span(src, i0, i0 + rows, b, k, n, out);
            i0 += rows;
            continue;
        };
        if let Some(turn) = &turn {
            transpose::transpose(turn);
        }
        for q0 in (0..total).step_by(4) {
            let cols = (n - q0 * PANEL).min(SIDE);
            let (j0, low, high) = (q0 * PANEL, |x: usize| x.min(16), |x: usize| x.saturating_sub(16));
            // straight into a grid whose rows or columns are contiguous, else by way of `sums`
            let (to, direct) = match grid {
                _ if count == 0 => (None, false),
                Some(g) if g.col == 1 => (Some(Store { p: g.p.offset(i0 as isize * g.row).add(j0), step: g.row * 4, first: low(rows), second: high(rows), lanes: cols, upright: 0 }), true),
                Some(g) if g.row == 1 => (Some(Store { p: g.p.add(i0).offset(j0 as isize * g.col), step: g.col * 4, first: low(cols), second: high(cols), lanes: rows, upright: 1 }), true),
                _ => (Some(Store { p: sums, step: SIDE as isize * 4, first: low(rows), second: high(rows), lanes: cols, upright: 0 }), false),
            };
            match to {
                None => sums.write_bytes(0, SIDE * SIDE),
                Some(to) => {
                    // a panel past the last reads the last again, its sums are dropped
                    let panels: [*const f32; 4] = core::array::from_fn(|p| b.as_ptr().add((q0 + p).min(total - 1) * k * PANEL));
                    tile::tile(table.as_ptr(), count, &panels, &to);
                }
            }
            if !direct {
                for r in 0..rows {
                    for c in 0..cols {
                        out.one(i0 + r, j0 + c, *sums.add(r * SIDE + c));
                    }
                }
            }
        }
        i0 += rows;
    }
    i0
}

#[cfg(test)]
mod tests;
