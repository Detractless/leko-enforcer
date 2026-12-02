use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use leko_voice::ui_bridge::process_phys_footprint_bytes;

fn parse_args(args: &[String]) -> Result<bool, String> {
    let mut ui = false;
    for arg in args {
        match arg.as_str() {
            "--help" | "-h" => return Err("usage: leko-voice [--ui]".to_string()),
            "--ui" => ui = true,
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(ui)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ui = match parse_args(&args) {
        Ok(v) => v,
        Err(msg) => {
            eprintln!("{msg}");
            return ExitCode::from(2);
        }
    };
    let rss_mb = process_phys_footprint_bytes() as f64 / (1024.0 * 1024.0);
    println!("{{\"status\":\"ready\",\"ui\":{ui},\"idle_mb\":{rss_mb:.2}}}");
    let _ = std::io::Write::flush(&mut std::io::stdout());
    if ui {
        loop {
            thread::sleep(Duration::from_secs(60));
        }
    }
    ExitCode::SUCCESS
}
