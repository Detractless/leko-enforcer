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
/// The longest path macOS takes.
pub const MAX_PATH: usize = 1024;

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

    /// The faint words of an empty text row, shown only as the placeholder of the box in the row
    /// that has the cursor. The Key row's are `paste your key`.
    pub fn hint(self) -> &'static str {
        match self {
            Field::Key => "paste your key",
            Field::Model => "as the service names it",
            Field::Address => "https://...",
            Field::Name => "shown in your list",
            Field::Command => "as you type it in Terminal",
            Field::Link => "name or link",
            Field::File => "path to a .gguf file",
            _ => "",
        }
    }

    /// True for a row that takes typed text (the File row too: a path is typed or pasted, or chosen with the folder mark).
    pub fn is_text(self) -> bool { !matches!(self, Field::Service | Field::Send) }

    /// The most letters the row takes.
    pub fn limit(self) -> usize {
        match self { Field::Address | Field::Link => MAX_ADDRESS, Field::Command => MAX_COMMAND, Field::Key => MAX_KEY, Field::File => MAX_PATH, _ => MAX_NAME }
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

/// True when `c` may go into `field`: every text field takes any printable letter, a key included
/// (spaces, quotes, backslashes and letters of any language); only line ends and control marks stay out.
pub fn takes(field: Field, c: char) -> bool { field.is_text() && !c.is_control() && !(field == Field::Key && matches!(c, '\u{2028}' | '\u{2029}')) }

/// Adds `c` to `text` when `field` takes it and has room; true when it was added.
pub fn push(field: Field, text: &mut String, c: char) -> bool {
    if !takes(field, c) || text.chars().count() >= field.limit() { return false; }
    text.push(c);
    true
}

/// Adds the letters of `pasted` that `field` takes, up to its limit. A line end or tab counts as a
/// space in every row but the Key row, which leaves them out; the key's ends are trimmed at Add.
pub fn push_all(field: Field, text: &mut String, pasted: &str) {
    for c in pasted.chars() {
        if field == Field::Key { push(field, text, c); } else { push(field, text, if c == '\n' || c == '\t' { ' ' } else { c }); }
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
        assert!(!push(Field::Name, &mut String::new(), '\u{7}'), "a control letter is dropped");
        assert!(!push(Field::Service, &mut String::new(), 'a'), "the service row takes no text");
    }

    #[test]
    fn the_file_row_takes_a_typed_or_pasted_path_up_to_1024_letters() {
        assert!(Field::File.is_text() && Field::File.hint() == "path to a .gguf file" && Field::File.limit() == 1024);
        let mut typed = String::new();
        for c in "/data/my models/a b.gguf".chars() { assert!(push(Field::File, &mut typed, c), "{c:?}"); }
        assert_eq!(typed, "/data/my models/a b.gguf");
        assert!(!push(Field::File, &mut typed, '\u{7}') && !push(Field::File, &mut typed, '\n'), "control marks stay out");
        let mut pasted = String::new();
        push_all(Field::File, &mut pasted, "/data/a\nb\tc\u{7}.gguf");
        assert_eq!(pasted, "/data/a b c.gguf", "a line break or tab counts as a space, a control mark is left out");
        let mut long = String::new();
        push_all(Field::File, &mut long, &"p".repeat(5000));
        assert_eq!(long.chars().count(), 1024, "the limit holds for a paste of 5000 letters");
        assert!(!push(Field::File, &mut long, 'x'));
        assert_eq!(fields(Way::File, 0), [Field::File, Field::Send]);
    }

    #[test]
    fn the_key_row_takes_spaces_and_every_other_printable_key() {
        let mut key = String::new();
        push_all(Field::Key, &mut key, "  sk-a\"b c\\d'e \u{e9}\u{4e2d}\n\r\t\u{2028}");
        assert_eq!(key, "  sk-a\"b c\\d'e \u{e9}\u{4e2d}", "spaces, quotes, a backslash and other languages enter; only line breaks and control marks stay out");
        let mut typed = String::new();
        for c in "a b".chars() { assert!(push(Field::Key, &mut typed, c), "{c:?} is taken one by one too"); }
        assert_eq!(typed, "a b", "a typed space does not vanish");
        assert!(!push(Field::Key, &mut typed, '\n') && !push(Field::Key, &mut typed, '\u{7}'));
        let mut long = String::new();
        push_all(Field::Key, &mut long, &format!("{}\n", "k ".repeat(2500)));
        assert_eq!(long.chars().count(), 1000, "the limit stays");
        wipe(&mut key);
        assert!(key.is_empty());
    }
}
