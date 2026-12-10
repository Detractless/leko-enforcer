//! Parity harness for the speed work.
//!   cargo run --release --example parity -- dump model.alk out.bin [--runs N] [--every N] [--plan name] [--outputs-only]
//!   cargo run --release --example parity -- compare ref.bin new.bin [--tol 1e-5] [--state-tol 5e-5]
//! `dump` runs every plan (or one) N times (default 4, state carried from run to run) on fixed
//! xorshift inputs, the same ones whatever the engine, and writes the raw f32 bits of every output
//! and of the final state after each run. `compare` prints, per plan and output, the largest absolute
//! difference, the largest relative one (|a-b| / max(|a|, |b|, 1e-6)) and the count of differing values;
//! it exits 1 when any max abs difference is not under the tolerance (default 1e-5) or a shape differs.
//! Named outputs (the audio samples) take `--tol` as an absolute bound. `<state>` holds internal
//! features up to about 50 in size (one float step there is 4e-6), so it has its own absolute bound,
//! `--state-tol` (default 5e-5), printed on its line.
//! `--outputs-only` leaves the state out of the dump, for long streams (thousands of runs); `--every N` keeps one run in N
//! (state too), so a stream of 30,000 runs can be checked at its end.
//! File: "ALKPAR1\0", then records: plan name, output name, run, count, count x f32 (all little-endian,
//! strings as u32 length + bytes).

use std::sync::Arc;

use alkove_engine::{Model, Session};

const MAGIC: &[u8; 8] = b"ALKPAR1\0";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let flag = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let code = match args.get(1).map(String::as_str) {
        Some("dump") if args.len() >= 4 => {
            let runs = flag("--runs").map_or(4, |n| n.parse().expect("--runs N"));
            let every = flag("--every").map_or(1, |n| n.parse().expect("--every N"));
            dump(&args[2], &args[3], (runs, every), flag("--plan"), !args.iter().any(|a| a == "--outputs-only"));
            0
        }
        Some("compare") if args.len() >= 4 => {
            let tol = |name: &str, default: f64| flag(name).map_or(default, |t| t.parse().expect("a tolerance"));
            compare(&args[2], &args[3], tol("--tol", 1e-5), tol("--state-tol", 5e-5))
        }
        _ => {
            eprintln!("usage: parity dump model.alk out.bin [--runs N] [--every N] [--plan name] [--outputs-only] | parity compare ref.bin new.bin [--tol 1e-5] [--state-tol 5e-5]");
            2
        }
    };
    std::process::exit(code);
}

struct Record {
    plan: String,
    output: String,
    run: u32,
    values: Vec<f32>,
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u32).to_le_bytes());
    out.extend(s.as_bytes());
}

fn dump(model_path: &str, out_path: &str, (runs, every): (u32, u32), only: Option<String>, with_state: bool) {
    let bytes = std::fs::read(model_path).expect("read the .alk");
    let model = Arc::new(Model::load(&bytes).expect("load"));
    let mut out = MAGIC.to_vec();
    for (p, plan) in model.plans().iter().enumerate() {
        if only.as_ref().is_some_and(|n| *n != plan.name) {
            continue;
        }
        let mut s = Session::of(model.clone(), p).unwrap();
        // a seed per plan name, so that running one plan alone gives the same inputs as running all
        let mut seed = plan.name.bytes().fold(0x2545_f491_4f6c_dd1du64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) | 1;
        let mut noise = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 40) as u32
        };
        for run in 0..runs {
            for io in plan.inputs() {
                for v in s.input_mut(&io.name).unwrap() {
                    // audio and print: noise in [-0.1, 0.1); the rest (indices, keys, values): 1 to 6
                    *v = if io.name == "audio" || io.name == "print" { (noise() as f32 / (1u32 << 24) as f32 - 0.5) * 0.2 } else { (1 + noise() % 6) as f32 };
                }
            }
            s.run();
            // long streams: keep one run in `every`
            if (run + 1) % every != 0 {
                continue;
            }
            let mut put = |name: &str, values: &[f32]| {
                put_str(&mut out, &plan.name);
                put_str(&mut out, name);
                out.extend(run.to_le_bytes());
                out.extend((values.len() as u32).to_le_bytes());
                values.iter().for_each(|v| out.extend(v.to_bits().to_le_bytes()));
            };
            for io in plan.outputs() {
                put(&io.name, s.output(&io.name).unwrap());
            }
            if with_state {
                let mut state = vec![0.0f32; plan.state_len()];
                s.state(&mut state);
                put("<state>", &state);
            }
        }
    }
    std::fs::write(out_path, &out).expect("write the dump");
    println!("wrote {} bytes to {out_path}", out.len());
}

fn read_dump(path: &str) -> Vec<Record> {
    let b = std::fs::read(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    assert!(b.len() >= 8 && &b[..8] == MAGIC, "{path}: not a parity dump");
    let mut at = 8;
    let u32_at = |at: &mut usize| {
        let v = u32::from_le_bytes(b[*at..*at + 4].try_into().unwrap());
        *at += 4;
        v
    };
    let str_at = |at: &mut usize| {
        let n = u32_at(at) as usize;
        let s = String::from_utf8(b[*at..*at + n].to_vec()).unwrap();
        *at += n;
        s
    };
    let mut records = Vec::new();
    while at < b.len() {
        let (plan, output) = (str_at(&mut at), str_at(&mut at));
        let run = u32_at(&mut at);
        let n = u32_at(&mut at) as usize;
        let values = (0..n).map(|i| f32::from_bits(u32::from_le_bytes(b[at + 4 * i..at + 4 * i + 4].try_into().unwrap()))).collect();
        at += 4 * n;
        records.push(Record { plan, output, run, values });
    }
    records
}

fn compare(a_path: &str, b_path: &str, tol: f64, state_tol: f64) -> i32 {
    let (a, b) = (read_dump(a_path), read_dump(b_path));
    let mut failed = a.len() != b.len();
    if failed {
        println!("FAIL: {} records in {a_path}, {} in {b_path}", a.len(), b.len());
    }
    // one line per (plan, output), over all runs
    let mut keys: Vec<(String, String)> = Vec::new();
    for r in &a {
        if !keys.iter().any(|k| k.0 == r.plan && k.1 == r.output) {
            keys.push((r.plan.clone(), r.output.clone()));
        }
    }
    println!("{:<24} {:<14} {:>9} {:>12} {:>12} {:>9}  verdict", "plan", "output", "values", "max abs", "max rel", "differing");
    for (plan, output) in keys {
        let (mut n, mut abs, mut rel, mut diff, mut bad) = (0usize, 0f64, 0f64, 0usize, false);
        let bound = if output == "<state>" { state_tol } else { tol };
        let same = |r: &&Record| r.plan == plan && r.output == output;
        for (x, y) in a.iter().filter(same).zip(b.iter().filter(same)) {
            if x.run != y.run || x.values.len() != y.values.len() {
                bad = true;
                continue;
            }
            n += x.values.len();
            for (&u, &v) in x.values.iter().zip(&y.values) {
                if u.to_bits() == v.to_bits() || (u.is_nan() && v.is_nan()) {
                    continue;
                }
                diff += 1;
                let (u, v) = (u as f64, v as f64);
                let d = (u - v).abs();
                if d.is_nan() || (u.is_nan() != v.is_nan()) {
                    bad = true;
                    continue;
                }
                abs = abs.max(d);
                bad |= d >= bound;
                rel = rel.max(d / u.abs().max(v.abs()).max(1e-6));
            }
        }
        let ok = !bad;
        failed |= !ok;
        println!("{plan:<24} {output:<14} {n:>9} {abs:>12.3e} {rel:>12.3e} {diff:>9}  {} (< {bound:e})", if ok { "ok" } else { "FAIL" });
    }
    println!("{}", if failed { "RESULT: FAIL" } else { "RESULT: PASS" });
    failed as i32
}
