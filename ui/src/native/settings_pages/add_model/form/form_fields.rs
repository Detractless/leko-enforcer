//! The fields of each add form, the services to choose from and the editing of one field.
//! Plain data with no drawing. The limits match what the helper program accepts, so a field the
//! bar takes is never too long for it.

/// The ways to add a model: a cloud one by key or by tool, a local one by Hugging Face name or by file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way { Key, Tool, Hub, File }

/// One row of a form. `Send` is the last row: it says "Add", "Checking" or why the add failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field { Service, Address, Model, Key, Name, Command, Link, File, Send }

/// The services (the word the helper knows, the name shown). The last one takes an address.
pub const SERVICES: [(&str, &str); 5] = [("openai", "OpenAI"), ("anthropic", "Anthropic"), ("google", "Google"), ("openrouter", "OpenRouter"), ("other", "Other")];

/// The place of "Other" in `SERVICES`.
pub const OTHER: usize = 4;

/// The longest a name (the model's or the tool's) can be: the same as the added list's limit.
pub const MAX_NAME: usize = 60;
const MAX_ADDRESS: usize = 300;
const MAX_COMMAND: usize = 500;
const MAX_KEY: usize = 1000;

impl Field {
    /// The row's name.
    pub fn title(self) -> &'static str {
        match self {
            Field::Service => "Service",
            Field::Address => "Address",
            Field::Model => "Model name",
            Field::Key => "Key",
            Field::Name => "Name",
            Field::Command => "Command",
            Field::Link => "Hugging Face",
            Field::File => "File",
            Field::Send => "Add",
        }
    }

    /// True for a row that takes typed text.
    pub fn is_text(self) -> bool { !matches!(self, Field::Service | Field::File | Field::Send) }

    /// The most letters the row takes.
    pub fn limit(self) -> usize {
        match self { Field::Address | Field::Link => MAX_ADDRESS, Field::Command => MAX_COMMAND, Field::Key => MAX_KEY, _ => MAX_NAME }
    }
}

/// The rows of a form, top to bottom. The address row is there only for "Other".
pub fn fields(way: Way, service: usize) -> Vec<Field> {
    match way {
        Way::Key if service == OTHER => vec![Field::Service, Field::Address, Field::Model, Field::Key, Field::Send],
        Way::Key => vec![Field::Service, Field::Model, Field::Key, Field::Send],
        Way::Tool => vec![Field::Name, Field::Command, Field::Send],
        Way::Hub => vec![Field::Link, Field::Send],
        Way::File => vec![Field::File, Field::Send],
    }
}

/// True when `c` may go into `field`: a key takes plain printable letters with no space or quote
/// (what the helper takes), any other text field takes any printable letter.
pub fn takes(field: Field, c: char) -> bool {
    if field == Field::Key { c.is_ascii_graphic() && !matches!(c, '"' | '\'' | '\\') } else { field.is_text() && !c.is_control() }
}

/// Adds `c` to `text` when `field` takes it and has room; true when it was added.
pub fn push(field: Field, text: &mut String, c: char) -> bool {
    if !takes(field, c) || text.chars().count() >= field.limit() { return false; }
    text.push(c);
    true
}

/// Adds the letters of `pasted` that `field` takes, up to its limit. A key loses the spaces and
/// line ends around it first; in another field a line end counts as a space.
pub fn push_all(field: Field, text: &mut String, pasted: &str) {
    let pasted = if field == Field::Key { pasted.trim() } else { pasted };
    for c in pasted.chars() {
        push(field, text, if c == '\n' || c == '\t' { ' ' } else { c });
    }
}

/// Wipes `text` so no copy of it stays in memory, then empties it.
pub fn wipe(text: &mut String) {
    let mut bytes = std::mem::take(text).into_bytes();
    bytes.fill(0);
    drop(bytes);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fields_follow_the_way_and_the_service() {
        assert_eq!(fields(Way::Key, 0), [Field::Service, Field::Model, Field::Key, Field::Send]);
        assert_eq!(fields(Way::Key, OTHER)[1], Field::Address);
        assert_eq!(fields(Way::Tool, 0), [Field::Name, Field::Command, Field::Send]);
        assert_eq!((fields(Way::Hub, 0), fields(Way::File, 0)), (vec![Field::Link, Field::Send], vec![Field::File, Field::Send]));
    }

    #[test]
    fn a_field_takes_only_what_it_may_and_stops_at_its_limit() {
        let mut name = String::new();
        push_all(Field::Name, &mut name, &"x".repeat(80));
        assert_eq!(name.chars().count(), MAX_NAME);
        let mut key = String::new();
        push_all(Field::Key, &mut key, "  sk-a\"b c\n");
        assert_eq!(key, "sk-abc", "the quote and the space are not taken, the ends are trimmed");
        assert!(!push(Field::Name, &mut String::new(), '\u{7}'), "a control letter is dropped");
        assert!(!push(Field::Service, &mut String::new(), 'a'), "the service row takes no text");
        wipe(&mut key);
        assert!(key.is_empty());
    }
}
