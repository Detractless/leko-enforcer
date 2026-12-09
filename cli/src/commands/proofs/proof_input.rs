//! Reads one typed answer for a seal or pass check. Stdin is read on its own thread with a time
//! limit, so a closed stdin (EOF), an empty line or a caller that never answers fails closed with
//! a clear message instead of hanging.

use std::io::BufRead;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// How long a person gets to type an answer; matches the typing challenge lifetime.
pub const ANSWER_WAIT: Duration = Duration::from_secs(600);

/// Where typed answers come from. The real one is stdin; tests script their own.
pub trait AnswerSource {
    /// One line without its newline, or a plain refusal message.
    fn read_answer(&mut self, wait: Duration) -> Result<String, String>;
}

/// Reads answers from this process's stdin.
pub struct StdinAnswers;

impl AnswerSource for StdinAnswers {
    fn read_answer(&mut self, wait: Duration) -> Result<String, String> {
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let mut line = String::new();
            let result = std::io::stdin().lock().read_line(&mut line).map(|count| (count, line));
            let _ = sender.send(result);
        });
        match receiver.recv_timeout(wait) {
            Ok(Ok((0, _))) => Err(no_answer()),
            Ok(Ok((_, line))) => nonempty(line),
            Ok(Err(error)) => Err(format!("The answer could not be read: {}. Nothing was changed.", error)),
            Err(_) => Err("No answer arrived in time, so nothing was changed.".to_string()),
        }
    }
}

fn no_answer() -> String {
    "No answer was typed (stdin is closed), so nothing was changed.".to_string()
}

/// Trims the line ending; an empty answer is a refusal.
pub fn nonempty(line: String) -> Result<String, String> {
    let trimmed = line.trim_end_matches(['\n', '\r']).to_string();
    if trimmed.is_empty() {
        Err("The answer was empty, so nothing was changed.".to_string())
    } else {
        Ok(trimmed)
    }
}

/// Answers given ahead of time, one per question. Running out is the same as a closed stdin.
pub struct ScriptedAnswers {
    pub lines: std::collections::VecDeque<String>,
}

impl ScriptedAnswers {
    pub fn new(lines: &[&str]) -> Self {
        ScriptedAnswers { lines: lines.iter().map(|line| line.to_string()).collect() }
    }
}

impl AnswerSource for ScriptedAnswers {
    fn read_answer(&mut self, _wait: Duration) -> Result<String, String> {
        match self.lines.pop_front() {
            Some(line) => nonempty(line),
            None => Err(no_answer()),
        }
    }
}
