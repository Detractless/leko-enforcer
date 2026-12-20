//! `glide-cpu-bench`: small commands for the x86 baseline, all on the CPU path only.
//! Results go to stdout as JSON lines, errors go to stderr. Exit 0 on success, 1 when a run,
//! a parity check, a `--limit` / `--max-ms` limit or a `compare` ratio fails, 2 on bad arguments
//! or any `pack-q8` failure.

mod bench;
mod compare;
mod cpu_details;
mod manifest;
mod pack_q8;
mod parity;

use std::path::PathBuf;
use std::process::ExitCode;

use cpu_details::{apply_threads, ThreadChoice};

const USAGE: &str = "usage: glide-cpu-bench manifest --model-dir DIR
       glide-cpu-bench parity [--model-dir DIR] [--threads physical|all|N] [--pages FILE] [--reference FILE] [--write-reference] [--limit X] [--ep cpu|metal]
       glide-cpu-bench bench [--model-dir DIR] [--runs N] [--threads physical|all|N] [--pages FILE] [--max-ms SHAPE=MS]...
       glide-cpu-bench pack-q8 --input FP16_PATH --output Q8_PATH [--stats FILE] [--self-contained] [--wi-gptq --calib FILE]
       glide-cpu-bench calib-stats --model-dir DIR --output FILE [--calib FILE] [--alpha A] [--threads N] [--expect-json FILE] [--from-json FILE]
       glide-cpu-bench compare --base A.json --new B.json --max-ratio SHAPE.STAGE=R [--max-ratio SHAPE.STAGE=R]...";
const DATA_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");

struct Options {
    model_dir: Option<PathBuf>,
    runs: usize,
    threads: ThreadChoice,
    pages: PathBuf,
    reference: PathBuf,
    write_reference: bool,
    /// Largest allowed score difference for `parity`.
    limit: f64,
    /// Execution provider for `parity`: cpu (default) or metal.
    ep: leko_glide::ExecutionProvider,
    /// Median limits for `bench`, one per shape.
    max_ms: Vec<(String, f64)>,
}

/// Read the flags that `command` accepts. Any other flag, a missing value, `--runs 0`, a
/// negative number, a bad `--threads` word, a bad `--limit` or a bad or repeated `--max-ms`
/// shape is an error.
fn parse_options(command: &str, args: &[String]) -> Result<Options, String> {
    let mut opts = Options {
        model_dir: None,
        runs: 3,
        threads: ThreadChoice::All,
        pages: PathBuf::from(DATA_DIR).join("facts_blob_regression_pages.json"),
        reference: PathBuf::from(DATA_DIR).join("facts_blob_m4_cpu_reference.json"),
        write_reference: false,
        limit: parity::PARITY_LIMIT,
        ep: leko_glide::ExecutionProvider::Cpu,
        max_ms: Vec::new(),
    };
    let allowed: &[&str] = match command {
        "manifest" => &["--model-dir"],
        "parity" => &["--model-dir", "--threads", "--pages", "--reference", "--write-reference", "--limit", "--ep"],
        "bench" => &["--model-dir", "--runs", "--threads", "--pages", "--max-ms"],
        other => return Err(format!("unknown command: {other}")),
    };
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        if !allowed.contains(&flag.as_str()) {
            return Err(format!("unknown argument for {command}: {flag}"));
        }
        if flag == "--write-reference" {
            opts.write_reference = true;
            continue;
        }
        let value = it.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--model-dir" => opts.model_dir = Some(PathBuf::from(value)),
            "--pages" => opts.pages = PathBuf::from(value),
            "--ep" => opts.ep = leko_glide::ExecutionProvider::parse(value).map_err(|e| e.to_string())?,
            "--reference" => opts.reference = PathBuf::from(value),
            "--limit" => {
                opts.limit = value
                    .parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite() && *x >= 0.0)
                    .ok_or_else(|| format!("--limit needs a number of 0 or more, got {value}"))?;
            }
            "--max-ms" => {
                let (shape, ms) = parse_max_ms(value)?;
                if opts.max_ms.iter().any(|(s, _)| *s == shape) {
                    return Err(format!("--max-ms given twice for {shape}"));
                }
                opts.max_ms.push((shape, ms));
            }
            "--runs" => {
                opts.runs = value
                    .parse::<usize>()
                    .ok()
                    .filter(|&n| n >= 1)
                    .ok_or_else(|| format!("--runs needs a whole number of 1 or more, got {value}"))?;
            }
            _ => {
                opts.threads = ThreadChoice::parse(value)
                    .ok_or_else(|| format!("--threads needs physical, all or a whole number of 1 or more, got {value}"))?;
            }
        }
    }
    if command == "manifest" && opts.model_dir.is_none() {
        return Err("manifest needs --model-dir DIR".to_string());
    }
    Ok(opts)
}

/// `SHAPE=MS` with a known shape and a time above 0.
fn parse_max_ms(value: &str) -> Result<(String, f64), String> {
    let bad = || format!("--max-ms needs SHAPE=MS with SHAPE one of {} and MS above 0, got {value}", bench::SHAPE_NAMES.join(", "));
    let (shape, ms) = value.split_once('=').ok_or_else(bad)?;
    let ms = ms.parse::<f64>().ok().filter(|x| x.is_finite() && *x > 0.0).ok_or_else(bad)?;
    if !bench::SHAPE_NAMES.contains(&shape) {
        return Err(bad());
    }
    Ok((shape.to_string(), ms))
}

fn run_command(command: &str, opts: &Options) -> Result<bool, String> {
    if command == "manifest" {
        let dir = opts.model_dir.as_deref().expect("checked while reading the flags");
        return manifest::run(dir).map(|_| true);
    }
    // The stage timers are read by the engine on every forward pass; set before any thread starts.
    if command == "bench" {
        std::env::set_var(leko_glide::msi::CPU_STAGES_ENV, "1");
    }
    let threads = apply_threads(opts.threads)?;
    let model_dir = opts.model_dir.as_deref();
    match command {
        "bench" => bench::run(model_dir, &opts.pages, opts.runs, &threads, &opts.max_ms),
        _ if opts.write_reference => {
            parity::write_reference(model_dir, &opts.pages, &opts.reference, &threads).map(|_| true)
        }
        _ => parity::run(model_dir, &opts.pages, &opts.reference, &threads, opts.limit, opts.ep),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, rest)) = args.split_first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if command == "compare" {
        return ExitCode::from(compare::run(rest, USAGE));
    }
    if command == "calib-stats" {
        return ExitCode::from(pack_q8::run_calib_stats(rest, USAGE));
    }
    if command == "pack-q8" {
        return ExitCode::from(pack_q8::run(rest, USAGE));
    }
    let opts = match parse_options(command, rest) {
        Ok(opts) => opts,
        Err(message) => {
            eprintln!("glide-cpu-bench: {message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run_command(command, &opts) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => {
            eprintln!("glide-cpu-bench: {command} failed, see the lines above");
            ExitCode::from(1)
        }
        Err(message) => {
            eprintln!("glide-cpu-bench: {message}");
            ExitCode::from(1)
        }
    }
}
