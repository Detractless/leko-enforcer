//! Legacy rule names: strip the old "Block " prefix and the "the ... app" wrapper, then give
//! equal names a numeric suffix so no two rules read the same.

/// "Block YouTube" -> "YouTube", "Block the Vivaldi app" -> "Vivaldi". A name with neither
/// wrapper, an empty name, or a name that would end up empty is returned unchanged.
pub fn strip_legacy_wrapper(name: &str) -> String {
    let trimmed = name.trim();
    let mut rest = trimmed;
    if let Some(head) = rest.get(..6) {
        if head.eq_ignore_ascii_case("block ") {
            rest = rest[6..].trim();
        }
    }
    if let (Some(start), Some(end)) = (rest.get(..4), rest.len().checked_sub(4).and_then(|at| rest.get(at..))) {
        if start.eq_ignore_ascii_case("the ") && end.eq_ignore_ascii_case(" app") && rest.len() > 8 {
            rest = rest[4..rest.len() - 4].trim();
        }
    }
    if rest.is_empty() {
        name.to_string()
    } else {
        rest.to_string()
    }
}

/// Clean every name, in order, and number later duplicates: "Anki", "Anki 2", "Anki 3".
pub fn clean_names(names: &[String]) -> Vec<String> {
    let mut taken: Vec<String> = Vec::new();
    let mut cleaned = Vec::with_capacity(names.len());
    for name in names {
        let base = strip_legacy_wrapper(name);
        let mut candidate = base.clone();
        let mut number = 2;
        while !base.is_empty() && taken.contains(&candidate.to_lowercase()) {
            candidate = format!("{base} {number}");
            number += 1;
        }
        taken.push(candidate.to_lowercase());
        cleaned.push(candidate);
    }
    cleaned
}
