//! The source scan: no spoken reply is written in the Rust code of `voice_rs/src`.

use std::path::{Path, PathBuf};

/// Sentences that stay in Rust on purpose: (file ending, text, reason).
const EXCEPTIONS: [(&str, &str, &str); 1] = [(
    "dialog/mod.rs",
    "A change is waiting for a yes: {}.",
    "router summary: read by the Stage 0 router model, never spoken or shown to the user",
)];

pub fn rust_files(folder: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(folder).unwrap().flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Every string literal of `src` with its 1-based start line. Comments and chars are skipped.
pub fn literals(src: &str) -> Vec<(usize, String)> {
    let chars: Vec<char> = src.chars().collect();
    let (mut found, mut line, mut i) = (Vec::new(), 1usize, 0usize);
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\n' => line += 1,
            '/' if chars.get(i + 1) == Some(&'/') => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
                continue;
            }
            '/' if chars.get(i + 1) == Some(&'*') => {
                while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                    if chars[i] == '\n' {
                        line += 1;
                    }
                    i += 1;
                }
                i += 2;
                continue;
            }
            '\'' => {
                let close = if chars.get(i + 1) == Some(&'\\') { i + 3 } else { i + 2 };
                if chars.get(close) == Some(&'\'') {
                    i = close;
                }
            }
            '"' => {
                let (start, mut text) = (line, String::new());
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' {
                        i += 1;
                        if chars.get(i) == Some(&'\n') {
                            line += 1;
                            while chars.get(i + 1).is_some_and(|c| c.is_whitespace()) {
                                i += 1;
                                if chars[i] == '\n' {
                                    line += 1;
                                }
                            }
                        } else if let Some(&escaped) = chars.get(i) {
                            text.push(if escaped == 'n' { ' ' } else { escaped });
                        }
                    } else {
                        if chars[i] == '\n' {
                            line += 1;
                        }
                        text.push(chars[i]);
                    }
                    i += 1;
                }
                found.push((start, text));
            }
            _ => {}
        }
        i += 1;
    }
    found
}

fn is_sentence(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_uppercase()) && text.contains(' ') && text.ends_with(['.', '?', '!'])
}

fn quiet_line(line: &str) -> bool {
    ["println!", "eprintln!", "panic!", "log::", "debug_assert", "assert", "unreachable!", "write!(f"].iter().any(|m| line.contains(m))
}

/// Every spoken-looking literal under `src` that is not an approved exception.
pub fn offenders() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    let mut bad = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let code = text.split("#[cfg(test)]").next().unwrap_or("");
        let lines: Vec<&str> = code.lines().collect();
        let name = file.strip_prefix(&root).unwrap().to_string_lossy().to_string();
        for (line, literal) in literals(code) {
            let source = lines.get(line - 1).copied().unwrap_or("");
            let approved = EXCEPTIONS.iter().any(|(end, text, _)| name.ends_with(end) && *text == literal);
            if is_sentence(&literal) && !quiet_line(source) && !approved {
                bad.push(format!("{name}:{line}: {literal}"));
            }
        }
    }
    bad
}

/// AC-002: "no spoken reply is hardcoded in voice_rs src"
#[test]
fn no_spoken_reply_is_hardcoded_in_voice_rs_src() {
    let bad = offenders();
    assert!(bad.is_empty(), "{} spoken sentences are still written in Rust:\n{}", bad.len(), bad.join("\n"));
    assert!(EXCEPTIONS.iter().all(|(_, _, reason)| !reason.is_empty()));
    assert!(is_sentence("Which one?") && !is_sentence("which one?") && !is_sentence("Done"));
    println!("no spoken reply is hardcoded in voice_rs src: ok");
}
