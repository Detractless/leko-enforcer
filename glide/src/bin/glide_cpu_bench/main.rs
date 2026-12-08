//! `glide-cpu-bench`: three small commands for the x86 baseline, all on the CPU path only.
//! Results go to stdout as JSON lines, errors go to stderr. Exit 0 on success, 1 when a run
//! or a parity check fails, 2 on bad arguments.

mod bench;
mod cpu_details;
mod manifest;
mod parity;

use std::path::PathBuf;
use std::process::ExitCode;

use cpu_details::{apply_threads, ThreadChoice};

const USAGE: &str = "usage: glide-cpu-bench manifest --model-dir DIR
       glide-cpu-bench parity [--model-dir DIR] [--threads physical|all|N] [--pages FILE] [--reference FILE] [--write-reference]
       glide-cpu-bench bench [--model-dir DIR] [--runs N] [--threads physical|all|N] [--pages FILE]";
const DATA_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data");

struct Options {
    model_dir: Option<PathBuf>,
    runs: usize,
    threads: ThreadChoice,
    pages: PathBuf,
    reference: PathBuf,
    write_reference: bool,
}

/// Read the flags that `command` accepts. Any other flag, a missing value, `--runs 0`, a
/// negative number or a bad `--threads` word is an error.
fn parse_options(command: &str, args: &[String]) -> Result<Options, String> {
    let mut opts = Options {
        model_dir: None,
        runs: 3,
        threads: ThreadChoice::All,
        pages: PathBuf::from(DATA_DIR).join("facts_blob_regression_pages.json"),
        reference: PathBuf::from(DATA_DIR).join("facts_blob_m4_cpu_reference.json"),
        write_reference: false,
    };
    let allowed: &[&str] = match command {
        "manifest" => &["--model-dir"],
        "parity" => &["--model-dir", "--threads", "--pages", "--reference", "--write-reference"],
        "bench" => &["--model-dir", "--runs", "--threads", "--pages"],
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
            "--reference" => opts.reference = PathBuf::from(value),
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
        "bench" => bench::run(model_dir, &opts.pages, opts.runs, &threads).map(|_| true),
        _ if opts.write_reference => {
            parity::write_reference(model_dir, &opts.pages, &opts.reference, &threads).map(|_| true)
        }
        _ => parity::run(model_dir, &opts.pages, &opts.reference, &threads),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, rest)) = args.split_first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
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
            eprintln!("glide-cpu-bench: parity failed, see the lines above");
            ExitCode::from(1)
        }
        Err(message) => {
            eprintln!("glide-cpu-bench: {message}");
            ExitCode::from(1)
        }
    }
}
