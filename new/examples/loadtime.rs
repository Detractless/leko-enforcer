//! cargo run --release --example loadtime -- model.alk [--open] [reps]: median milliseconds of Model::load (bytes read once) or Model::open (path), over reps loads.

use std::time::Instant;

use alkove_engine::Model;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let reps: usize = args.iter().skip(2).find_map(|a| a.parse().ok()).unwrap_or(20);
    let bytes = std::fs::read(&args[1]).expect("read the .alk");
    let mut ms: Vec<f64> = (0..reps)
        .map(|_| {
            let t = Instant::now();
            let m = if args.iter().any(|a| a == "--open") { open(&args[1]) } else { Model::load(&bytes).expect("load") };
            let e = t.elapsed().as_secs_f64() * 1e3;
            std::hint::black_box(m);
            e
        })
        .collect();
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("{} load median {:.3} ms (min {:.3}, max {:.3}) over {reps}", args[1], ms[reps / 2], ms[0], ms[reps - 1]);
}

fn open(path: &str) -> Model {
    Model::open(path).expect("open")
}
