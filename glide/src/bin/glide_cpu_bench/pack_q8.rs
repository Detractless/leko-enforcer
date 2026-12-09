//! `glide-cpu-bench pack-q8 --input FP16_PATH --output Q8_PATH`: packs an FP16 `.glidem` into
//! a `.glidem-q8`. Prints one JSON line on success. Any bad argument or failure prints a plain
//! message on stderr and exits 2, and never leaves a partial output file.

use std::path::PathBuf;
use std::time::Instant;

use leko_glide::msi::q8_cpu::pack_q8_file;

/// `--input` and `--output`, each exactly once, and nothing else.
fn parse(args: &[String]) -> Result<(PathBuf, PathBuf), String> {
    let (mut input, mut output) = (None, None);
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let slot = match flag.as_str() {
            "--input" => &mut input,
            "--output" => &mut output,
            other => return Err(format!("unknown argument for pack-q8: {other}")),
        };
        let value = it.next().filter(|v| !v.is_empty()).ok_or_else(|| format!("{flag} needs a value"))?;
        if slot.replace(PathBuf::from(value)).is_some() {
            return Err(format!("{flag} given twice"));
        }
    }
    match (input, output) {
        (Some(i), Some(o)) => Ok((i, o)),
        _ => Err("pack-q8 needs --input FP16_PATH and --output Q8_PATH".to_string()),
    }
}

/// Runs the command and returns the process exit code.
pub fn run(args: &[String], usage: &str) -> u8 {
    let (input, output) = match parse(args) {
        Ok(paths) => paths,
        Err(message) => {
            eprintln!("glide-cpu-bench: {message}\n{usage}");
            return 2;
        }
    };
    let started = Instant::now();
    match pack_q8_file(&input, &output) {
        Ok(summary) => {
            let line = serde_json::json!({
                "command": "pack-q8",
                "tensors": summary.tensors,
                "quantized": summary.quantized,
                "bytes": summary.bytes,
                "seconds": (started.elapsed().as_secs_f64() * 100.0).round() / 100.0,
            });
            println!("{line}");
            0
        }
        Err(e) => {
            eprintln!("glide-cpu-bench: pack-q8 failed: {e}");
            2
        }
    }
}
