//! Takes a short description out of a model's README: the first real paragraph. Front matter,
//! HTML, headings, images, badges, tables, code and lines that are only a link are skipped. A
//! link inside a sentence keeps its words and loses its address. The result is cleaned and cut
//! to 300 characters.

use super::net_text::{clean, cut_words, without_entities};

pub const MAX: usize = 300;
/// A paragraph shorter than this is a label, not a description.
const SHORTEST: usize = 25;

fn only_a_link(line: &str) -> bool {
    let t = line.trim();
    (t.starts_with('[') && t.ends_with(')') && t.matches("](").count() == 1 && t.find("](").is_some_and(|i| t[i..].find(' ').is_none())) || t.starts_with("http")
}

/// Drops every `![alt](address)`, also inside a link.
fn without_images(line: &str) -> String {
    let (mut out, mut rest) = (String::new(), line);
    while let Some(at) = rest.find("![") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        match after.find("](").and_then(|m| after[m..].find(')').map(|e| m + e)) {
            Some(end) => rest = &after[end + 1..],
            None => { rest = after; }
        }
    }
    out.push_str(rest);
    out
}

/// A list mark needs a space after it; a rule line (only dashes, stars, underscores) is not text.
fn is_mark_line(t: &str) -> bool {
    let mut cs = t.chars();
    let first = cs.next();
    (matches!(first, Some('-' | '*' | '+')) && cs.next().is_none_or(|c| c == ' ' || c == '\t'))
        || (t.len() >= 3 && t.chars().all(|c| matches!(c, '-' | '*' | '_' | ' ')))
}

/// A command line or a how-to-run line is not a sentence about the model.
fn is_command(text: &str) -> bool {
    let l = text.to_ascii_lowercase();
    ["ollama run", "llama-cli", "llama-server", "pip install", "git clone", "huggingface-cli", "lm studio:", "llama.cpp:", "$ ", "curl ", "llama.cpp", "colab", "http://", "https://", "you can add /", "/think"].iter().any(|k| l.contains(k))
}

/// `[words](address)` becomes `words`; formatting marks are dropped.
fn plain_words(line: &str) -> String {
    let mut out = String::new();
    let line = without_images(line);
    let mut rest = line.as_str();
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match (after.find("]("), after.find(')')) {
            (Some(mid), Some(end)) if mid < end => { out.push_str(&after[..mid]); rest = &after[end + 1..]; }
            _ => { out.push('['); rest = after; }
        }
    }
    out.push_str(rest);
    out.chars().filter(|c| !matches!(c, '*' | '`' | '_')).collect()
}

/// The first real paragraph, or none.
pub fn first_paragraph(markdown: &str) -> Option<String> {
    let mut lines = markdown.lines().peekable();
    if lines.peek().is_some_and(|l| l.trim() == "---") {
        lines.next();
        for l in lines.by_ref() { if l.trim() == "---" { break; } }
    }
    let (mut para, mut fenced) = (Vec::<String>::new(), false);
    for line in lines {
        let t = line.trim();
        if t.starts_with("```") || t.starts_with("~~~") { fenced = !fenced; continue; }
        let skip = fenced || t.starts_with(['#', '<', '!', '|', '>']) || is_mark_line(t) || only_a_link(&without_images(t).trim().to_string());
        if t.is_empty() || skip {
            // A how-to-run paragraph first means the card has no plain description: later text is no better.
            if let Some(done) = finish(&mut para) { return done; }
            continue;
        }
        para.push(plain_words(t));
    }
    finish(&mut para).flatten()
}

/// `Some(Some(text))` is a real paragraph, `Some(None)` a command paragraph (stop), `None` too little to count.
fn finish(para: &mut Vec<String>) -> Option<Option<String>> {
    let joined = without_entities(&para.join(" "));
    para.clear();
    let text = cut_words(&clean(&joined, 2000), MAX);
    if text.chars().count() < SHORTEST || !text.chars().any(char::is_alphabetic) { return None; }
    Some((!is_command(&text)).then_some(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_matter_html_headings_images_and_links_are_skipped() {
        let md = "---\nlicense: mit\n---\n<div align=\"center\">x</div>\n# Title\n![logo](a.png)\n[Paper](https://x.org)\n\nQwen3 is a **small** model that [reads](https://x.org) and writes well.\nIt runs fast.\n\nSecond paragraph.";
        assert_eq!(first_paragraph(md).as_deref(), Some("Qwen3 is a small model that reads and writes well. It runs fast."));
        assert_eq!(first_paragraph("# Only a title\n![x](y)"), None);
        let long = format!("{}.", "word ".repeat(200));
        assert!(first_paragraph(&long).map(|t| t.chars().count()).is_some_and(|n| (MAX - 8..=MAX).contains(&n)));
    }

    #[test]
    fn bold_starts_images_in_links_entities_and_commands_are_handled() {
        assert_eq!(first_paragraph("**SmolLM3** is a small model that reasons well.").as_deref(), Some("SmolLM3 is a small model that reasons well."));
        assert_eq!(first_paragraph("- a list item that is long enough to count\n\n[![Blog](https://x.org/a.png)](https://x.org)\n\nA real sentence about the model here."), Some("A real sentence about the model here.".into()));
        assert_eq!(first_paragraph("Ollama: ollama run hf.co/a/b &nbsp;·&nbsp; LM Studio: open it"), None);
        let cut = first_paragraph(&format!("{} multilingual support for many more words.", "word ".repeat(56))).unwrap();
        assert!(cut.ends_with("...") && !cut.ends_with("sup..."), "{cut}");
    }
}
