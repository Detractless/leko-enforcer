//! The q8 forward on a real model (set `LEKO_GLIDE_Q8_GATES_DIR` to a folder holding the FP16
//! `.glidem` and its `.glidem-q8`): one reused workspace gives the same bits as a fresh one,
//! on 1, 2 and 4 threads, stays within 16 MiB, and allocates nothing inside the layer loop
//! once warm.

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use rayon::{ThreadPool, ThreadPoolBuilder};

use super::{IN_GATE_POOL, LOOP_ALLOCS, LOOP_DEPTH};
use crate::msi::engine::StageClock;
use crate::msi::packed_weights::PackedWeights;
use crate::msi::q8_cpu::forward_pass::{cpu_forward, LAYER_LOOP_HOOK};
use crate::msi::q8_cpu::{Q8Weights, Workspace};

const ENV: &str = "LEKO_GLIDE_Q8_GATES_DIR";
const LIMIT_BYTES: usize = 16 << 20;

fn loop_hook(on: bool) {
    if IN_GATE_POOL.with(Cell::get) {
        if on {
            LOOP_DEPTH.fetch_add(1, Ordering::Relaxed);
        } else {
            LOOP_DEPTH.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

fn pool(threads: usize) -> ThreadPool {
    ThreadPoolBuilder::new().num_threads(threads).start_handler(|_| IN_GATE_POOL.with(|c| c.set(true))).build().expect("pool")
}

fn forward(w: &PackedWeights, q: &Q8Weights, ws: &mut Workspace, len: usize) -> Vec<f32> {
    let ids: Vec<i64> = (0..len).map(|i| 7 + (i * 37 % 20_000) as i64).collect();
    let mask = vec![1i64; len];
    let out = cpu_forward(w, Some(q), ws, &ids, &mask, 1, len, &mut StageClock(None)).expect("forward");
    out[0].clone()
}

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

#[test]
fn reused_workspace_is_exact_bounded_and_allocation_free() {
    let Some(dir) = std::env::var_os(ENV).map(PathBuf::from) else {
        println!("Q8_GATES_REAL_MODEL=skipped");
        return;
    };
    let fp16_path = dir.join("glide-0.4b-fp16.glidem");
    let w = PackedWeights::open(&fp16_path).expect("open FP16");
    let q = Q8Weights::open(&dir.join("glide-0.4b-fp16.glidem-q8")).expect("open q8");
    q.check_source(&fp16_path, &w).expect("q8 file matches the FP16 file");
    let _ = LAYER_LOOP_HOOK.set(loop_hook);

    let mut first: Option<Vec<u32>> = None;
    let mut peak = 0usize;
    for threads in [1, 2, 4] {
        let p = pool(threads);
        p.install(|| {
            let mut ws = Workspace::default();
            let a = forward(&w, &q, &mut ws, 264);
            let short = forward(&w, &q, &mut ws, 113);
            LOOP_ALLOCS.store(0, Ordering::Relaxed);
            let c = forward(&w, &q, &mut ws, 264);
            let warm = LOOP_ALLOCS.load(Ordering::Relaxed);
            assert_eq!(bits(&a), bits(&c), "1x264 differs after a 1x113 call on {threads} threads");
            assert_eq!(bits(&short), bits(&forward(&w, &q, &mut Workspace::default(), 113)), "1x113 differs from a fresh workspace");
            assert_eq!(warm, 0, "{warm} allocations inside the layer loop after warm-up on {threads} threads");
            peak = peak.max(ws.bytes());
            match &first {
                Some(f) => assert_eq!(f, &bits(&a), "{threads} threads differ from 1 thread"),
                None => first = Some(bits(&a)),
            }
        });
    }
    println!("Q8_WORKSPACE_BYTES={peak}");
    assert!(peak <= LIMIT_BYTES, "workspace holds {peak} bytes");
    println!("Q8_GATES_REAL_MODEL=ran");
}
