//! The three lines the pill writes when the user answers from the footer, and the words a picked
//! option stands for. A pick is the same words the user would have said.

use std::path::PathBuf;

use serde_json::Value;

/// One footer answer, with the question it answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FooterLine {
    Pick { node: String, id: String },
    Text { node: String, id: String, text: String },
    File { node: String, id: String, path: PathBuf },
}

impl FooterLine {
    /// The open question this answer is for.
    pub fn node(&self) -> &str {
        match self {
            FooterLine::Pick { node, .. } | FooterLine::Text { node, .. } | FooterLine::File { node, .. } => node,
        }
    }
}

/// True for a raw pill line that is a footer answer (not a plain action word).
pub fn is_footer_line(line: &str) -> bool {
    line.starts_with('{') && line.contains("\"footer_")
}

/// Reads one pill line. None for any other action, a missing field, empty text or an empty path.
pub fn parse(line: &str) -> Option<FooterLine> {
    let value: Value = serde_json::from_str(line).ok()?;
    let field = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_string).filter(|s| !s.trim().is_empty());
    let (node, id) = (field("node")?, field("id")?);
    match value.get("action")?.as_str()? {
        "footer_pick" => Some(FooterLine::Pick { node, id }),
        "footer_text" => Some(FooterLine::Text { node, id, text: field("text")? }),
        "footer_file" => Some(FooterLine::File { node, id, path: PathBuf::from(field("path")?) }),
        _ => None,
    }
}

/// The words of the option `id` in `footer` (the footer of the open question), or None when the
/// option is not offered or is a type or upload option (those never arrive as a pick).
pub fn spoken_words(footer: &Value, node: &str, id: &str) -> Option<String> {
    if footer["node"].as_str()? != node {
        return None;
    }
    let option = footer["options"].as_array()?.iter().find(|o| o["id"].as_str() == Some(id))?;
    match option["mode"].as_str()? {
        "select" | "say" => option["label"].as_str().map(str::to_string),
        _ => None,
    }
}
