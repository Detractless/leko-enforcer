//! Cleans every text that came from the network before it is kept or shown. Control and
//! direction-changing characters and markup are dropped, white space is folded to single spaces and
//! the text is cut to its limit on a character boundary. Nothing from the network is ever a link
//! to open: pages are built from a checked repo name by the app.

/// Characters that hide or flip text: direction marks and isolates, zero-width marks, the byte order mark.
fn is_hidden(c: char) -> bool {
    matches!(c, '\u{061C}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
}

/// Drops `<...>` spans (an unclosed one runs to the end), then any stray angle bracket.
fn without_markup(text: &str) -> String {
    let (mut out, mut inside) = (String::new(), false);
    for c in text.chars() {
        match (inside, c) {
            (false, '<') => inside = true,
            (true, '>') => { inside = false; out.push(' '); }
            (false, '>') => {}
            (false, c) => out.push(c),
            (true, _) => {}
        }
    }
    out
}

/// The text with no markup, no control or hidden character and single spaces, at most `max` characters.
pub fn clean(text: &str, max: usize) -> String {
    let plain = without_markup(text);
    let kept: String = plain.chars().filter(|c| !is_hidden(*c)).map(|c| if c.is_control() { ' ' } else { c }).collect();
    let folded = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    folded.chars().take(max).collect::<String>().trim_end().to_string()
}

/// Turns the few plain entities into their characters and drops every other `&name;`.
pub fn without_entities(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        match tail.find(';').filter(|e| *e <= 8) {
            Some(end) => {
                match &tail[1..end] { "nbsp" => out.push(' '), "amp" => out.push('&'), "quot" => out.push('"'), "apos" | "#39" => out.push('\''), _ => {} }
                rest = &tail[end + 1..];
            }
            None => { out.push('&'); rest = &tail[1..]; }
        }
    }
    out.push_str(rest);
    out
}

/// The text cut to at most `max` characters at the end of a word, with "..." when it was cut.
pub fn cut_words(text: &str, max: usize) -> String {
    if text.chars().count() <= max { return text.to_string(); }
    let head: String = text.chars().take(max.saturating_sub(3)).collect();
    let whole = match head.rfind(' ') { Some(at) if at > 0 => &head[..at], _ => head.as_str() };
    format!("{}...", whole.trim_end_matches(|c: char| c == ',' || c == ';' || c == ':' || c.is_whitespace()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entities_decode_and_a_cut_ends_on_a_word() {
        assert_eq!(without_entities("a&nbsp;&middot;&nbsp;b &amp; c & d"), "a  b & c & d");
        assert_eq!(cut_words("short", 10), "short");
        assert_eq!(cut_words("multilingual support for many languages", 24), "multilingual support...");
    }

    #[test]
    fn markup_hidden_marks_and_controls_are_dropped_and_the_cut_is_on_a_character() {
        assert_eq!(clean("Hi <b>there</b>\u{202E}evil\u{0007}\n\tok", 100), "Hi there evil ok");
        assert_eq!(clean("a <script x", 100), "a");
        assert_eq!(clean("a <script>x</script>", 100), "a x");
        assert_eq!(clean("\u{FEFF}\u{200B}x", 100), "x");
        assert_eq!(clean("ééééé", 3), "ééé");
    }
}
