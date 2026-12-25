//! Running the user's own command. Its words are separate arguments, there is no shell, the
//! prompt is on its input and the trimmed output is the answer. The tool stays in the process
//! group of this program, so the caller's group kill on a timeout or a new turn reaches it.

use std::io::{Read, Write};
use std::process::{Command, Stdio};

use super::tool_find;
use crate::fail::Fail;

const OUTPUT_CAP: usize = 256 * 1024;

/// Splits the typed words: spaces separate, `'...'` is literal, `"..."` takes `\"` and `\\`, and a
/// backslash outside quotes takes the next character. An open quote is an error.
pub fn split_words(text: &str) -> Result<Vec<String>, Fail> {
    let (mut words, mut word, mut open) = (Vec::new(), String::new(), false);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                open = true;
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(x) => word.push(x),
                        None => return Err(Fail::new("bad_args", "a quote in the arguments is not closed")),
                    }
                }
            }
            '"' => {
                open = true;
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') if matches!(chars.peek(), Some('"' | '\\')) => word.push(chars.next().unwrap_or('\\')),
                        Some(x) => word.push(x),
                        None => return Err(Fail::new("bad_args", "a quote in the arguments is not closed")),
                    }
                }
            }
            '\\' => { open = true; word.push(chars.next().unwrap_or('\\')); }
            c if c.is_whitespace() => {
                if open || !word.is_empty() { words.push(std::mem::take(&mut word)); open = false; }
            }
            c => { open = true; word.push(c); }
        }
    }
    if open || !word.is_empty() { words.push(word); }
    Ok(words)
}

/// Starts the command with the prompt on its input and returns its trimmed output.
pub fn run(command: &str, args: &str, prompt: &str) -> Result<String, Fail> {
    let words = split_words(args)?;
    let mut child = Command::new(command)
        .args(&words)
        .env("PATH", tool_find::search_path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Fail::new("tool_not_run", "that command could not be started"))?;
    let (mut stdin, mut stdout) = match (child.stdin.take(), child.stdout.take()) {
        (Some(i), Some(o)) => (i, o),
        _ => return Err(Fail::new("tool_failed", "the command has no input or output")),
    };
    let text = prompt.to_string();
    let writer = std::thread::spawn(move || { let _ = stdin.write_all(text.as_bytes()); });
    let mut out = Vec::new();
    let _ = (&mut stdout).take(OUTPUT_CAP as u64 + 1).read_to_end(&mut out);
    if out.len() > OUTPUT_CAP {
        let _ = child.kill();
        let _ = child.wait();
        return Err(Fail::new("too_big", "the command printed too much"));
    }
    let status = child.wait().map_err(|_| Fail::new("tool_failed", "the command did not finish"))?;
    let _ = writer.join();
    if !status.success() { return Err(Fail::new("tool_failed", "the command ended with an error")); }
    let answer = String::from_utf8_lossy(&out).trim().to_string();
    if answer.is_empty() { return Err(Fail::new("empty", "the command printed nothing")); }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> { split_words(text).unwrap() }

    #[test]
    fn words_split_like_a_shell_would_without_running_one() {
        assert_eq!(words("-p  --flag"), vec!["-p", "--flag"]);
        assert_eq!(words(r#"a "b c" 'd e' f\ g"#), vec!["a", "b c", "d e", "f g"]);
        assert_eq!(words(r#""say \"hi\"" ''"#), vec![r#"say "hi""#, ""]);
        assert_eq!(words("a; rm -rf x $(id) `id` | cat"), vec!["a;", "rm", "-rf", "x", "$(id)", "`id`", "|", "cat"]);
        assert!(words("").is_empty() && words("   ").is_empty());
        assert_eq!(split_words("'open").unwrap_err().why, "bad_args");
        assert_eq!(split_words("\"open").unwrap_err().why, "bad_args");
    }
}
