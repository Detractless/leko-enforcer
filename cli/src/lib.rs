pub mod arguments;
pub mod browser_guard;
pub mod clock;
pub mod commands;
pub mod daily_driver;
pub mod services;

use std::ffi::OsString;
use std::io::Write;

use arguments::{EXIT_OK, EXIT_REFUSED, EXIT_USAGE};

fn parsed(raw: &[OsString], err: &mut dyn Write) -> Result<arguments::CliArgs, i32> {
    let args: Vec<String> = raw
        .iter()
        .map(|value| value.to_string_lossy().into_owned())
        .collect();
    arguments::parse(&args).map_err(|message| {
        let _ = writeln!(err, "{}", message);
        EXIT_USAGE
    })
}

pub fn run(raw: &[OsString], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    match parsed(raw, err) {
        Ok(args) => {
            let result = commands::dispatch(&args, out, err);
            finish(result, err)
        }
        Err(code) => code,
    }
}

/// Like `run`, but an unlock command reads its clock, answers and prompts from `env`; errors
/// go to `env.prompt`. Tests use this to script the real proof checks.
pub fn run_with_env(raw: &[OsString], out: &mut dyn Write, env: &mut commands::proofs::ProofEnv) -> i32 {
    let args = match parsed(raw, &mut *env.prompt) {
        Ok(args) => args,
        Err(code) => return code,
    };
    let result = match commands::dispatch_unlock(&args, out, env) {
        Some(result) => result,
        None => commands::dispatch(&args, out, &mut *env.prompt),
    };
    finish(result, &mut *env.prompt)
}

fn finish(result: commands::CommandResult, err: &mut dyn Write) -> i32 {
    match result {
        Ok(()) => EXIT_OK,
        Err((message, code)) => {
            let _ = writeln!(err, "{}", message);
            if code == EXIT_USAGE {
                EXIT_USAGE
            } else {
                EXIT_REFUSED
            }
        }
    }
}
