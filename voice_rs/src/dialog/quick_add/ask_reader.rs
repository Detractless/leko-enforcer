//! Reads the two quick-add sentences: "block this tab for an hour" and "add this site to Social".
//! Only the words are read here; the site comes from the front tab, never from the sentence.

use regex::Regex;

/// What the sentence asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// Block the front tab's site; `rest` is whatever follows the tab words, a length or nothing.
    Block { rest: String },
    /// Add the front tab's site to the rule called `rule`.
    Add { rule: String },
}

const LEAD: &str = r"^\W*(?:(?:please|ok|okay|hey|so|can you|could you|will you|go ahead and|just)\W+)*";
const TAB: &str = r"(?:this|the current|my current|the active|current) (?:tab|site|website|page)";

fn block_pattern() -> Option<Regex> {
    Regex::new(&format!(r"(?is){LEAD}block {TAB}\b(.*)$")).ok()
}

fn add_pattern() -> Option<Regex> {
    Regex::new(&format!(r"(?is){LEAD}(?:add|put) {TAB} (?:to|into|in|on) (.+?)\W*$")).ok()
}

/// The quick-add ask in `text`, or None when the words are about anything else.
pub fn read(text: &str) -> Option<Ask> {
    if let Some(found) = block_pattern()?.captures(text) {
        return Some(Ask::Block { rest: found[1].trim().to_string() });
    }
    let found = add_pattern()?.captures(text)?;
    Some(Ask::Add { rule: found[1].trim().to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_block_and_add_phrases() {
        assert_eq!(read("Block this tab for an hour"), Some(Ask::Block { rest: "for an hour".into() }));
        assert_eq!(read("Please block this site."), Some(Ask::Block { rest: ".".into() }));
        assert_eq!(read("Add this site to Social"), Some(Ask::Add { rule: "Social".into() }));
        assert_eq!(read("add this tab to the Social rule."), Some(Ask::Add { rule: "the Social rule".into() }));
        assert_eq!(read("block youtube"), None);
    }
}
