//! The Mac notification that warns before an unprotected browser closes. The guard warns once per
//! countdown, so one countdown is one notification. The words are the shared `[browser]` lines.

use std::io;
use std::process::{Command, Stdio};

use leko_core::enforcement::browser_guard::guard_speech::event_line;
use leko_core::enforcement::browser_guard::GuardEvent;

/// Sends one line of text to the screen. Tests put their own in place of the real one.
pub type NoticeSender = Box<dyn Fn(&str) -> io::Result<()>>;

/// The text is an argument of the script, never part of it, so a browser name cannot run anything.
const SCRIPT: [&str; 3] = ["on run argv", "display notification (item 1 of argv) with title \"Leko\"", "end run"];

/// The real sender. It returns at once: a slow Notification Center never holds up the guard.
pub fn mac_notification() -> NoticeSender {
    Box::new(|text| {
        let mut command = Command::new("/usr/bin/osascript");
        for line in SCRIPT {
            command.args(["-e", line]);
        }
        let mut child = command.arg("--").arg(text).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        std::thread::spawn(move || match child.wait() {
            Ok(status) if status.success() => {}
            Ok(status) => eprintln!("[leko] the closing notification was not shown ({status})"),
            Err(why) => eprintln!("[leko] the closing notification was not shown: {why}"),
        });
        Ok(())
    })
}

/// Show the warning for `event` with the shared words.
pub fn show(sender: &NoticeSender, event: &GuardEvent) -> io::Result<()> {
    sender(&event_line(event))
}
