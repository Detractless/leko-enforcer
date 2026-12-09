#![cfg(unix)]
//! Contract live-app-rules-zeronode-wave2: Rust page facts, live app rules and the content-aware
//! verdict cache. The mock glide worker is a `#!/bin/sh` script made runnable with unix file
//! modes, so this file is compiled only on unix (Mac and Linux).
//!
//! The global allocator below counts net heap bytes per thread, so the cache memory bar
//! (AC-015) is measured, not estimated.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

mod wave2 {
    pub mod cli_pickup;
    pub mod live_rules;
    pub mod mock_glide;
    pub mod page_facts;
    pub mod policy_packs;
    pub mod verdict_cache;
}

thread_local! {
    static NET_BYTES: Cell<isize> = const { Cell::new(0) };
}

fn count(delta: isize) {
    let _ = NET_BYTES.try_with(|net| net.set(net.get() + delta));
}

/// Heap bytes allocated and not yet freed by the calling thread since it started.
pub fn net_bytes_on_this_thread() -> isize {
    NET_BYTES.try_with(Cell::get).unwrap_or(0)
}

struct CountingAlloc;

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            count(layout.size() as isize);
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc_zeroed(layout);
        if !ptr.is_null() {
            count(layout.size() as isize);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
        count(-(layout.size() as isize));
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let moved = System.realloc(ptr, layout, new_size);
        if !moved.is_null() {
            count(new_size as isize - layout.size() as isize);
        }
        moved
    }
}

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc;
