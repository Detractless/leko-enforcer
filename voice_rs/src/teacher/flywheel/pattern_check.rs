//! The gate a learned pattern must pass before it is saved. A pattern too short to be a request,
//! one that is a canned phrase, and one that equals an answer word or an option label of any
//! question would swallow words the dialogue already owns, so each is refused.

use crate::dialog::spec;
use crate::dialog::spec::spec_wording::phrases::canned;
use crate::playbook::turn_hit::normalize;

fn plain(text: &str) -> String {
    normalize(text).split(|c: char| !(c.is_alphanumeric() || c == '\'')).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Ok when `pattern` may be learned, else the reason.
pub fn check(pattern: &str) -> Result<(), String> {
    let said = plain(pattern);
    let words = said.split(' ').filter(|w| !w.is_empty()).count();
    let letters = said.chars().filter(|c| c.is_alphabetic()).count();
    if words < 2 && letters < 8 {
        return Err("the pattern is too short".to_string());
    }
    if canned(&said).is_some() {
        return Err("the pattern is a canned phrase".to_string());
    }
    for spec in [spec::current(), spec::default_spec()] {
        let owned = spec.nodes.values().flat_map(|node| node.options.iter()).flat_map(|o| o.hears.iter().chain(std::iter::once(&o.label)));
        if owned.into_iter().any(|phrase| plain(phrase) == said) {
            return Err("the pattern is an answer word or an option label".to_string());
        }
    }
    Ok(())
}
