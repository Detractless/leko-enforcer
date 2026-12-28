//! Runs the command line inside the test process. A test file includes this file as a module.

use std::ffi::OsString;

/// Runs `leko` with `args` in this process: exit code, standard output and error output.
pub fn call(args: &[&str]) -> (i32, String, String) {
    let raw: Vec<OsString> = args.iter().map(OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = leko_cli::run(&raw, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}
