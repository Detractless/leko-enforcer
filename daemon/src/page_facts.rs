//! Page facts made in Rust, byte for byte the line that the page-regions single-page extractor
//! script printed. That script stays in the repo as the reference and is never run. Its regexes are
//! copied as hand-written scans: ASCII-only case folding, the JS whitespace set (no U+0085),
//! entity decode in the script's fixed order, a cut at 20000 UTF-16 units that can leave a lone
//! high surrogate, and JSON.stringify string escaping.

/// Most UTF-16 code units of page text kept, as `String.prototype.slice(0, 20000)` did.
pub const FACTS_MAX_UTF16: usize = 20_000;

/// Tags whose whole block, through a matching close tag, is dropped before tags are stripped.
const BLOCK_TAGS: [&str; 4] = ["script", "style", "noscript", "svg"];

/// The JSON line the node script printed for this page, without its trailing newline.
pub fn page_facts_line(url: &str, html: &str) -> String {
    let found_title = page_title(html);
    let title = if !found_title.is_empty() { found_title.as_str() } else { url };
    let text = collapse_js_space(&strip_tags(&remove_blocks(html), " "));
    let text = decode_entities(&text);
    let (kept, lone) = cut_utf16(&text, FACTS_MAX_UTF16);
    let item_count = count_sentences(kept, lone.is_some());
    let mut out = String::with_capacity(kept.len() + title.len() + 120);
    out.push_str("{\"title\":");
    push_json_string(&mut out, title, None);
    out.push_str(",\"status\":\"fallback_text\",\"method\":\"fallback_text\",\"item_count\":");
    out.push_str(&item_count.to_string());
    out.push_str(",\"facts\":");
    push_json_string(&mut out, kept, lone);
    out.push('}');
    out
}

/// JS `\s`: tab, LF, VT, FF, CR, space, NBSP, U+1680, U+2000 to U+200A, U+2028, U+2029,
/// U+202F, U+205F, U+3000 and U+FEFF. U+0085 is not in the set.
pub fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}'
            | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

/// `String.prototype.trim`.
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

fn find_byte(hay: &[u8], byte: u8, from: usize) -> Option<usize> {
    hay.get(from..)?.iter().position(|&b| b == byte).map(|i| i + from)
}

fn starts_with_ci(hay: &[u8], at: usize, needle: &[u8]) -> bool {
    hay.get(at..at + needle.len()).is_some_and(|s| s.eq_ignore_ascii_case(needle))
}

/// First index at or after `from` where `needle` (ASCII, starting with `<`) matches, ASCII case-insensitive.
fn find_ci(hay: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    let mut pos = from;
    while let Some(lt) = find_byte(hay, b'<', pos) {
        if starts_with_ci(hay, lt, needle) {
            return Some(lt);
        }
        pos = lt + 1;
    }
    None
}

/// `html.match(/<title[^>]*>([\s\S]*?)<\/title>/i)`, tags stripped with no space, then trimmed.
/// If the first `<title` has no `>` and later close tag, no later one can, so one try is enough.
fn page_title(html: &str) -> String {
    let b = html.as_bytes();
    let Some(open) = find_ci(b, b"<title", 0) else { return String::new() };
    let Some(gt) = find_byte(b, b'>', open + 6) else { return String::new() };
    let Some(close) = find_ci(b, b"</title>", gt + 1) else { return String::new() };
    js_trim(&strip_tags(&html[gt + 1..close], "")).to_string()
}

/// Remembers the last close tag found for one block name, so text with many unclosed blocks
/// is still scanned once (searches only move forward).
#[derive(Clone, Copy)]
enum CloseMemo {
    Unknown,
    At { searched_from: usize, found: usize },
    Never { searched_from: usize },
}

fn close_after(b: &[u8], name: &str, from: usize, memo: &mut CloseMemo) -> Option<usize> {
    match *memo {
        CloseMemo::At { searched_from, found } if searched_from <= from && from <= found => return Some(found),
        CloseMemo::Never { searched_from } if searched_from <= from => return None,
        _ => {}
    }
    let mut pos = from;
    let found = loop {
        let Some(lt) = find_ci(b, b"</", pos) else { break None };
        if starts_with_ci(b, lt + 2, name.as_bytes()) && b.get(lt + 2 + name.len()) == Some(&b'>') {
            break Some(lt);
        }
        pos = lt + 1;
    };
    *memo = match found {
        Some(at) => CloseMemo::At { searched_from: from, found: at },
        None => CloseMemo::Never { searched_from: from },
    };
    found
}

/// `.replace(/<(script|style|noscript|svg)[\s\S]*?<\/\1>/gi, ' ')`. The names share no prefix,
/// so at most one can start at any `<`; the close tag repeats the name in any ASCII case.
fn remove_blocks(html: &str) -> String {
    let b = html.as_bytes();
    let mut out = String::with_capacity(html.len());
    let mut memo = [CloseMemo::Unknown; 4];
    let (mut copied, mut pos) = (0usize, 0usize);
    while let Some(lt) = find_byte(b, b'<', pos) {
        let Some(k) = BLOCK_TAGS.iter().position(|t| starts_with_ci(b, lt + 1, t.as_bytes())) else {
            pos = lt + 1;
            continue;
        };
        let name = BLOCK_TAGS[k];
        match close_after(b, name, lt + 1 + name.len(), &mut memo[k]) {
            Some(close) => {
                out.push_str(&html[copied..lt]);
                out.push(' ');
                copied = close + name.len() + 3;
                pos = copied;
            }
            None => pos = lt + 1,
        }
    }
    out.push_str(&html[copied..]);
    out
}

/// `.replace(/<[^>]+>/g, with)`: a `<` up to the next `>`, with at least one byte between them.
fn strip_tags(text: &str, with: &str) -> String {
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut copied, mut pos) = (0usize, 0usize);
    while let Some(lt) = find_byte(b, b'<', pos) {
        let Some(gt) = find_byte(b, b'>', lt + 1) else { break };
        if gt == lt + 1 {
            pos = lt + 1;
            continue;
        }
        out.push_str(&text[copied..lt]);
        out.push_str(with);
        copied = gt + 1;
        pos = copied;
    }
    out.push_str(&text[copied..]);
    out
}

/// `.replace(/\s+/g, ' ').trim()` with the JS whitespace set.
fn collapse_js_space(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut gap = false;
    for c in text.chars() {
        if is_js_space(c) {
            gap = true;
            continue;
        }
        if gap && !out.is_empty() {
            out.push(' ');
        }
        gap = false;
        out.push(c);
    }
    out
}

/// The script's `decode`: six plain global replaces in this order, so `&amp;lt;` ends as `<`.
fn decode_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    text.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

/// `.slice(0, max)` in UTF-16 units: the kept text and, when the cut splits a pair, its high surrogate.
fn cut_utf16(text: &str, max: usize) -> (&str, Option<u16>) {
    let mut units = 0usize;
    for (at, c) in text.char_indices() {
        let width = c.len_utf16();
        if units + width > max {
            let lone = (units < max).then(|| {
                let mut pair = [0u16; 2];
                c.encode_utf16(&mut pair)[0]
            });
            return (&text[..at], lone);
        }
        units += width;
    }
    (text, None)
}

/// `facts.split(/(?<=[.!?])\s+/).filter((line) => line.trim().length > 1).length`, lengths in
/// UTF-16 units. A lone surrogate can only end the text, so it only joins the last piece.
fn count_sentences(kept: &str, lone: bool) -> usize {
    let long_enough = |piece: &str, extra: usize| {
        let t = if extra > 0 { piece.trim_start_matches(is_js_space) } else { js_trim(piece) };
        t.encode_utf16().count() + extra > 1
    };
    let mut count = 0usize;
    let mut start = 0usize;
    let mut prev: Option<char> = None;
    let mut chars = kept.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if is_js_space(c) && matches!(prev, Some('.' | '!' | '?')) {
            let mut end = at + c.len_utf8();
            while let Some(&(next_at, next)) = chars.peek() {
                if !is_js_space(next) {
                    break;
                }
                end = next_at + next.len_utf8();
                chars.next();
            }
            count += usize::from(long_enough(&kept[start..at], 0));
            start = end;
            prev = None;
            continue;
        }
        prev = Some(c);
    }
    count + usize::from(long_enough(&kept[start..], usize::from(lone)))
}

/// `JSON.stringify` of a string: short escapes for `"` `\` and BS FF LF CR TAB, `\u00xx` in
/// lowercase hex for other controls and for a lone surrogate; everything else as is.
fn push_json_string(out: &mut String, text: &str, lone: Option<u16>) {
    fn unicode_escape(out: &mut String, unit: u16) {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        out.push_str("\\u");
        for shift in [12u16, 8, 4, 0] {
            out.push(HEX[usize::from((unit >> shift) & 0xf)] as char);
        }
    }
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => unicode_escape(out, c as u16),
            c => out.push(c),
        }
    }
    if let Some(unit) = lone {
        unicode_escape(out, unit);
    }
    out.push('"');
}
