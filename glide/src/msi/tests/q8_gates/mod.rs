//! Gates for the q8 path: kernel exactness against the portable tile, quantizer math, file
//! checks and workspace reuse. Model-free unless a test says otherwise.

#[cfg(target_arch = "x86_64")]
mod instruction_rates;
mod kernel_exactness;
mod kernel_speed_probe;
mod q8_file_checks;
mod quant_math;
mod reference_kernels;
mod workspace_reuse;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

thread_local! {
    /// Set by the start handler of the gate pools: only their threads are ever counted.
    pub(super) static IN_GATE_POOL: Cell<bool> = const { Cell::new(false) };
}

/// Pool threads that are inside a layer loop right now (set through `LAYER_LOOP_HOOK`).
pub(super) static LOOP_DEPTH: AtomicUsize = AtomicUsize::new(0);
/// Allocations made by gate pool threads while a layer loop runs.
pub(super) static LOOP_ALLOCS: AtomicUsize = AtomicUsize::new(0);

struct CountingAlloc;

fn counting() -> bool {
    LOOP_DEPTH.load(Ordering::Relaxed) > 0 && IN_GATE_POOL.try_with(Cell::get).unwrap_or(false)
}

// SAFETY: forwards every call to `System` unchanged and only bumps a counter.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if counting() {
            LOOP_ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l)
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        if counting() {
            LOOP_ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        System.alloc_zeroed(l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if counting() {
            LOOP_ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        System.realloc(p, l, n)
    }
}

#[global_allocator]
static COUNTING: CountingAlloc = CountingAlloc;

/// Deterministic xorshift64* stream for the exactness inputs.
pub(super) struct Rng(u64);

impl Rng {
    pub(super) fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub(super) fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A code in -127..=127.
    pub(super) fn code(&mut self) -> i8 {
        ((self.next() >> 33) % 255) as i32 as i8 - 127
    }

    /// A positive scale, about 1e-4 to 1e-1, with every 7th one exactly 0.0.
    pub(super) fn scale(&mut self) -> f32 {
        let r = self.next() >> 33;
        if r % 7 == 0 {
            0.0
        } else {
            1e-4 * (1.0 + (r % 1000) as f32)
        }
    }
}
