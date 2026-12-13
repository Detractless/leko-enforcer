//! A hand-written edit distance (insert, delete, change one letter) and a 0 to 1 similarity
//! built on it. About 20 lines, so no fuzzy-match crate is needed.

/// The fewest single letter edits that turn `a` into `b`.
pub fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            let cost = usize::from(ca != cb);
            row[j + 1] = (row[j] + 1).min(above + 1).min(diagonal + cost);
            diagonal = above;
        }
    }
    row[b.len()]
}

/// 1.0 for equal texts, falling to 0.0 as the edits approach the longer length.
pub fn similarity(a: &str, b: &str) -> f32 {
    let longest = a.chars().count().max(b.chars().count());
    if longest == 0 {
        return 1.0;
    }
    1.0 - distance(a, b) as f32 / longest as f32
}
