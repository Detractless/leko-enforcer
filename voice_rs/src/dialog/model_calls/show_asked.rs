//! The app's own reader for a message that asks to see the rules or the usage. It is only used when
//! the model sent no tool, so a small model that forgot the show tool still gets the card. The six
//! words are the whole reader; a real question about the rules has none of them and stays with the model.

use super::shown_card::Shown;
use crate::dialog::usage_answers::period_words;

/// The words that ask for a showing.
const SHOW_WORDS: [&str; 6] = ["show", "list", "see", "display", "open", "view"];

/// The card the message plainly asks for: the usage card (with the period it names) or the rules table.
pub fn read(message: &str) -> Option<Shown> {
    let lower = message.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    let has = |list: &[&str]| words.iter().any(|word| list.contains(word));
    if !has(&SHOW_WORDS) {
        return None;
    }
    match (has(&["usage"]), has(&["rules"])) {
        (true, _) => Some(Shown::Usage(period_words::read(&words.join(" ")))),
        (_, true) => Some(Shown::Rules),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialog::usage_answers::period_words::Period;

    #[test]
    fn a_plain_ask_to_show_is_read_and_a_question_is_not() {
        for word in SHOW_WORDS {
            assert_eq!(read(&format!("{word} my rules")), Some(Shown::Rules), "{word}");
        }
        assert_eq!(read("Show my usage this week"), Some(Shown::Usage(Period::ThisWeek)));
        assert_eq!(read("can you list the rules please"), Some(Shown::Rules));
        assert_eq!(read("Do my rules run on weekends"), None);
        assert_eq!(read("show me a picture"), None);
        assert_eq!(read("what is usage"), None);
    }
}
